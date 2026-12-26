plugins {
    kotlin("multiplatform") version "2.4.10"
    kotlin("plugin.serialization") version "2.4.10"
}
kotlin {
    jvm("desktop")
    jvmToolchain(21)
    sourceSets {
        commonMain {
            kotlin.srcDir("../vendor/innertubex-0.6.0/src/commonMain/kotlin")
            resources.srcDir("../vendor/innertubex-0.6.0/src/commonMain/resources")
            dependencies {
                api("io.ktor:ktor-client-core:3.5.2")
                api("org.jetbrains.kotlinx:kotlinx-serialization-json:1.11.0")
                api("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.11.0")
                implementation("io.ktor:ktor-client-content-negotiation:3.5.2")
                implementation("io.ktor:ktor-serialization-kotlinx-json:3.5.2")
                implementation("io.github.dokar3:quickjs-kt:1.0.14")
            }
        }
        val desktopMain by getting {
            kotlin.srcDir("../vendor/innertubex-0.6.0/src/desktopMain/kotlin")
            dependencies { implementation("io.ktor:ktor-client-okhttp:3.5.2") }
        }
        // Holds ConnectionCheck, a plain program, so no test library is needed.
        val desktopTest by getting
    }
}
// Takes about ten seconds. Kept out of installEngine, so a slow computer cannot fail the setup.
val checkConnections by tasks.registering(JavaExec::class) {
    val tests = kotlin.jvm("desktop").compilations["test"]
    classpath(tests.output.allOutputs, tests.runtimeDependencyFiles)
    mainClass = "ConnectionCheck"
}
tasks.register<Sync>("installEngine") {
    dependsOn("desktopJar")
    into(layout.buildDirectory.dir("install/lib"))
    from(tasks.named("desktopJar"))
    from(configurations.named("desktopRuntimeClasspath"))
}
