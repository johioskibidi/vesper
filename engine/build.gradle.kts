plugins {
    kotlin("jvm") version "2.5.0"
}

group = "dev.vesper"
version = "0.1.0"

repositories {
    mavenCentral()
}

dependencies {
    implementation("com.formdev:flatlaf:3.8")
    implementation("com.fifesoft:rsyntaxtextarea:4.1.0")
    implementation("com.google.code.gson:gson:2.15.0")
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}

java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

tasks.jar {
    archiveFileName.set("vesper-engine.jar")
    manifest {
        attributes["Main-Class"] = "vesper.engine.MainKt"
        attributes["Implementation-Title"] = "Vesper Engine"
        attributes["Implementation-Version"] = "0.1.0"
    }
    duplicatesStrategy = DuplicatesStrategy.EXCLUDE
    from(configurations.runtimeClasspath.get().map { if (it.isDirectory) it else zipTree(it) })
    exclude("META-INF/*.SF", "META-INF/*.DSA", "META-INF/*.RSA", "META-INF/MANIFEST.MF")
}
