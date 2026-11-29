package io.easydoge.km

import java.util.ArrayDeque
import java.util.concurrent.Executor
import javax.crypto.Cipher
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertSame
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.runBlocking

class WalletPromptSessionTest {
    @Test
    fun cancelledCallerDoesNotLaunchAQueuedPrompt() = runBlocking {
        val executor = QueuedExecutor()
        val session = WalletPromptSession()
        var launches = 0
        val request = async(start = CoroutineStart.UNDISPATCHED) {
            session.authenticate(executor) {
                launches++
                error("The cancelled request launched a prompt")
            }
        }
        request.cancelAndJoin()
        executor.drain()
        assertEquals(0, launches)

        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        val retry = async(start = CoroutineStart.UNDISPATCHED) {
            session.authenticate(executor) { complete ->
                val cancel = {}
                complete(Result.success(cipher))
                cancel
            }
        }
        executor.drain()
        assertSame(cipher, retry.await())
    }

    @Test
    fun cancellationDismissesOnlyItsPromptAndWaitsForItsTerminalCallback() = runBlocking {
        val executor = QueuedExecutor()
        val session = WalletPromptSession()
        var dismissals = 0
        lateinit var completeFirst: (Result<Cipher>) -> Unit
        val first = async(start = CoroutineStart.UNDISPATCHED) {
            session.authenticate(executor) { complete ->
                completeFirst = complete
                { dismissals++ }
            }
        }
        executor.drain()
        first.cancelAndJoin()
        assertEquals(0, dismissals)
        executor.drain()
        assertEquals(1, dismissals)

        assertFailsWith<WalletAuthenticationException> {
            session.authenticate(executor) { error("A competing prompt launched") }
        }

        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        completeFirst(Result.success(cipher))
        assertTrue(first.isCancelled)

        lateinit var completeRetry: (Result<Cipher>) -> Unit
        val retry = async(start = CoroutineStart.UNDISPATCHED) {
            session.authenticate(executor) { complete ->
                completeRetry = complete
                {}
            }
        }
        executor.drain()
        completeFirst(Result.failure(WalletAuthenticationException("Duplicate callback")))
        assertTrue(retry.isActive)
        completeRetry(Result.success(cipher))
        assertSame(cipher, retry.await())
        assertEquals(1, dismissals)
    }

    private class QueuedExecutor : Executor {
        private val tasks = ArrayDeque<Runnable>()

        override fun execute(command: Runnable) {
            tasks.addLast(command)
        }

        fun drain() {
            while (tasks.isNotEmpty()) tasks.removeFirst().run()
        }
    }
}
