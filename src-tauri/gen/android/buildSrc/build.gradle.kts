plugins {
    `kotlin-dsl`
}

gradlePlugin {
    plugins {
        create("pluginsForCoolKids") {
            id = "rust"
            implementationClass = "RustPlugin"
        }
    }
}

repositories {
    google()
    mavenCentral()
}

dependencies {
    compileOnly(gradleApi())
    implementation("com.android.tools.build:gradle:9.5.2")
    // AGP kéo theo Kotlin cũ hơn; LiteRT-LM cần từ 2.3 trở lên.
    implementation("org.jetbrains.kotlin:kotlin-gradle-plugin:2.4.0")
}

