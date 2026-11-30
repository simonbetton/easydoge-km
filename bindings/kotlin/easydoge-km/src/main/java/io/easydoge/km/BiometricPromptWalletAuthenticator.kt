package io.easydoge.km

import android.app.Activity
import android.os.Build
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity
import java.util.concurrent.Executor
import java.util.concurrent.atomic.AtomicBoolean
import javax.crypto.Cipher
import kotlinx.coroutines.suspendCancellableCoroutine

/**
 * A [WalletAuthenticator] that shows the AndroidX `BiometricPrompt`, bound to the wallet cipher
 * through `BiometricPrompt.CryptoObject`.
 *
 * [currentActivity] must return the foreground activity, which must be an
 * `androidx.fragment.app.FragmentActivity` (React Native and AppCompat activities are).
 * Never call the store from `runBlocking` on the main thread: the prompt needs the main thread.
 */
class BiometricPromptWalletAuthenticator(
    private val title: String = "Unlock Dogecoin wallet secret",
    private val negativeButtonText: String = "Cancel",
    private val currentActivity: () -> Activity?,
) : WalletAuthenticator {
    override suspend fun authorize(cipher: Cipher, protection: StoredWalletProtection): Cipher {
        val activity = currentActivity() as? FragmentActivity
            ?: throw WalletAuthenticationException(
                "Stored wallet authentication requires a foreground FragmentActivity",
            )
        val promptInfo = promptInfo(protection)
        val mainExecutor = ContextCompat.getMainExecutor(activity)
        return promptSession.authenticate(mainExecutor) { complete ->
            check(!activity.isFinishing && !activity.supportFragmentManager.isStateSaved) {
                "Stored wallet authentication requires a resumed activity"
            }
            val callback = object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                    val authorized = result.cryptoObject?.cipher
                    if (authorized == null) {
                        complete(
                            Result.failure(
                                WalletAuthenticationException("Authentication result did not include the wallet cipher"),
                            ),
                        )
                    } else {
                        complete(Result.success(authorized))
                    }
                }

                override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                    complete(Result.failure(WalletAuthenticationException("Stored wallet authentication failed: $errString", errorCode)))
                }
                // A rejected attempt is nonterminal. AndroidX keeps the prompt open.
            }
            val prompt = BiometricPrompt(activity, mainExecutor, callback)
            prompt.authenticate(promptInfo, BiometricPrompt.CryptoObject(cipher))
            prompt::cancelAuthentication
        }
    }

    private companion object {
        // AndroidX shares callback ownership with other prompts in the same activity.
        val promptSession = WalletPromptSession()
    }

    private fun promptInfo(protection: StoredWalletProtection): BiometricPrompt.PromptInfo {
        val builder = BiometricPrompt.PromptInfo.Builder().setTitle(title)
        when (WalletProtectionPolicy.keyAuthPolicy(protection, Build.VERSION.SDK_INT).authenticators) {
            WalletKeyAuthenticators.BiometricStrong ->
                builder
                    .setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG)
                    // Required whenever the device credential is not an allowed authenticator.
                    .setNegativeButtonText(negativeButtonText)
            WalletKeyAuthenticators.BiometricStrongOrDeviceCredential ->
                // A negative button must NOT be set when the device credential is allowed.
                builder.setAllowedAuthenticators(
                    BiometricManager.Authenticators.BIOMETRIC_STRONG or
                        BiometricManager.Authenticators.DEVICE_CREDENTIAL,
                )
            WalletKeyAuthenticators.None ->
                error("Stored wallet protection no-prompt does not use an authenticator")
        }
        return builder.build()
    }
}

/** Owns one SDK prompt until the main thread sees its terminal callback. */
internal class WalletPromptSession {
    private val active = AtomicBoolean(false)

    suspend fun authenticate(
        mainExecutor: Executor,
        launch: ((Result<Cipher>) -> Unit) -> (() -> Unit),
    ): Cipher = suspendCancellableCoroutine { continuation ->
        if (!active.compareAndSet(false, true)) {
            continuation.resumeWith(Result.failure(WalletAuthenticationException("Wallet authentication is already in progress")))
            return@suspendCancellableCoroutine
        }

        val settled = AtomicBoolean(false)
        // Only the main executor creates or invokes the platform cancellation action.
        var cancelPrompt: (() -> Unit)? = null
        fun complete(result: Result<Cipher>) {
            if (!settled.compareAndSet(false, true)) return
            active.set(false)
            continuation.resumeWith(result)
        }

        continuation.invokeOnCancellation {
            mainExecutor.execute {
                if (!settled.get()) {
                    try {
                        cancelPrompt?.invoke()
                    } catch (error: Exception) {
                        complete(Result.failure(error))
                    }
                }
            }
        }

        mainExecutor.execute {
            try {
                if (continuation.isActive) {
                    cancelPrompt = launch(::complete)
                } else if (settled.compareAndSet(false, true)) {
                    active.set(false)
                }
            } catch (error: Exception) {
                complete(Result.failure(error))
            }
        }
    }
}
