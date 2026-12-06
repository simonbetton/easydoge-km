plugins {
    id("com.android.application")
}

android {
    namespace = "io.easydoge.km.fixture"
    compileSdk {
        version = release(36) {
            minorApiLevel = 1
        }
    }

    defaultConfig {
        applicationId = "io.easydoge.km.fixture"
        minSdk = 24
        ndk {
            abiFilters += "arm64-v8a"
        }
    }
}

dependencies {
    implementation(project(":easydoge-km"))
}
