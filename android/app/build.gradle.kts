import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// A chave de assinatura fica fora do projeto, na pasta do usuário. Sem ela, o APK sai sem assinatura.
val keys = File(System.getProperty("user.home"), ".streamdeck-virtual/assinatura.properties")
    .takeIf { it.exists() }?.let { file -> Properties().apply { file.inputStream().use(::load) } }

android {
    namespace = "app.streamdeckvirtual.deck"
    compileSdk = 35

    defaultConfig {
        applicationId = "app.streamdeckvirtual.deck"
        minSdk = 26
        targetSdk = 35
        versionCode = 6
        versionName = "1.4.0"
    }

    if (keys != null) signingConfigs.create("entrega") {
        storeFile = File(System.getProperty("user.home"), ".streamdeck-virtual/assinatura.p12")
        storeType = "pkcs12"
        storePassword = keys.getProperty("senha")
        keyAlias = "deck"
        keyPassword = keys.getProperty("senha")
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
            signingConfig = signingConfigs.findByName("entrega")
        }
    }
    buildFeatures.compose = true
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions.jvmTarget = "17"
    packaging.resources.excludes += setOf("META-INF/**", "kotlin/**", "**/*.kotlin_metadata", "DebugProbesKt.bin")
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2025.05.00"))
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.animation:animation")
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
    implementation("com.google.android.gms:play-services-code-scanner:16.1.0")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20240303")
}
