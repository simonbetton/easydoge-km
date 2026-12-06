plugins {
    id("com.android.library")
}

android {
    namespace = "io.easydoge.km"
    compileSdk {
        version = release(36) {
            minorApiLevel = 1
        }
    }

    defaultConfig {
        minSdk = 24
    }
}

kotlin {
    jvmToolchain(17)
}

val desktopJna = configurations.create("desktopJna") {
    isCanBeConsumed = false
}

// JVM tests need the desktop dispatch binary bundled in the JAR. Remove
// the Android AAR from their classpath before supplying the desktop artifact.
configurations.configureEach {
    if (name.endsWith("UnitTestRuntimeClasspath")) {
        exclude(group = "net.java.dev.jna", module = "jna")
    }
}

dependencies {
    val jna = "net.java.dev.jna:jna:5.19.1"
    compileOnly(jna)
    runtimeOnly("net.java.dev.jna:jna:5.19.1@aar")

    add(desktopJna.name, jna)
    testRuntimeOnly(files(desktopJna))
    implementation("androidx.biometric:biometric:1.4.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.11.0")
    testImplementation(kotlin("test-junit"))
    testImplementation("junit:junit:4.13.2")
}
