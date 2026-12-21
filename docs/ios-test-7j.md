# Brain sur iOS — Guide de test gratuit (7 jours)

Ce guide permet de compiler et d'installer **Brain** sur un iPhone physique **sans compte Apple Developer payant (0 €)**, grâce au profil personnel Xcode (*Personal Team*, valable 7 jours renouvelables).

## Prérequis sur le Mac

- **Xcode** installé et ouvert au moins une fois (licence acceptée)
- **Rust** avec les cibles iOS :
  ```sh
  rustup target add aarch64-apple-ios aarch64-apple-ios-sim
  ```
- **Node 20+** (`npx @tauri-apps/cli@2`) et **Homebrew** (`xcodegen`, `libimobiledevice`, `pod`)
- Ton iPhone branché en USB (avec le **Mode Développeur** activé dans *Réglages → Confidentialité et sécurité → Mode Développeur*)

## 1. Configurer ton compte Apple gratuit dans Xcode (une seule fois)

1. Ouvre **Xcode → Settings (⌘,) → Accounts**.
2. Clique sur **+** → **Apple Account** et connecte-toi avec ton identifiant Apple habituel.
3. Xcode crée automatiquement une équipe gratuite *(Personal Team)*.

## 2. Générer le projet Xcode (si `crates/app/gen/apple` n'existe pas)

```sh
cd crates/app
npx @tauri-apps/cli@2 ios init
```

La configuration iOS dédiée ([tauri.ios.conf.json](../crates/app/tauri.ios.conf.json)) utilise l'identifiant `xyz.qrogeret.brain` (sans modifier l'identifiant macOS `app.brain.notes` ni ta base locale).

## 3. Lancer sur iPhone (ou Simulateur)

### Option A — Via Xcode (le plus simple pour le 1er test sur iPhone)

```sh
cd crates/app
npx @tauri-apps/cli@2 ios dev --open
```

Dans Xcode qui s'ouvre :
1. Sélectionne la cible **brain-app_iOS** → onglet **Signing & Capabilities**.
2. Coche **Automatically manage signing** et choisis ton **Personal Team**.
   *(Si l'identifiant `xyz.qrogeret.brain` est refusé, ajoute un suffixe unique comme `xyz.qrogeret.brain.dev`.)*
3. Choisis ton iPhone dans la barre du haut et clique sur **▶ Run (⌘R)**.
4. Sur l'iPhone au premier lancement : *Réglages → Général → VPN et gestion de l'appareil* → fais confiance à ton profil développeur.

### Option B — Sur le Simulateur iOS (sans iPhone branché)

```sh
cd crates/app
npx @tauri-apps/cli@2 ios dev "iPhone 18 Pro"
```

### Build de vérification hors ligne (sans signature)

```sh
cd crates/app
npx @tauri-apps/cli@2 ios build --debug --target aarch64 --no-sign --archive-only --ci
```

## Ce qui fonctionne sur iOS (test 7 jours)

- Notes Markdown (CodeMirror 6), liens `[[ ]]` (tap → pilule « Ouvrir »), rétroliens, boards (liste, Kanban avec bouton 1-tap « Déplacer » par carte, canvas tactile avec pinch-to-zoom 2 doigts et double-tap), diagrammes Mermaid (éditeur empilé plein écran), dessins Excalidraw (plein écran safe-area), tâches, révision espacée, thèmes.
- **Navigation & écriture mobile** : tiroir latéral avec geste *swipe* bord gauche, barre de navigation basse (`Aujourd'hui`, `Accueil`, `Note`, `Chercher`, `Chat`), barre d'outils rapide au-dessus du clavier (`H`, `☑`, `•`, `[[`, `/`, `@`, masquer clavier), inspecteur et Chat IA en panneaux plein écran, gestion des *safe areas* (Dynamic Island / barre Home) et du clavier virtuel.
- **Secrets** : stockés dans le **Trousseau iOS** (`keyring` `apple-native`).
- **Synchronisation & sauvegarde** : **S3 / Cloudflare R2** et **WebDAV** fonctionnent immédiatement entre Mac et iPhone ; **Export / Import `.json`** fonctionne nativement sur iOS via la feuille de partage (AirDrop / Fichiers) et le sélecteur Fichiers / iCloud Drive.
- **Chat & Agents IA** : via **OpenRouter** (ou Ollama sur ton réseau local / Tailscale).
- **Client MCP** : serveurs **MCP HTTP** (Streamable HTTP).

## Limites connues du mode test gratuit (7 jours)

- **Expiration 7 jours** : avec un compte Apple gratuit, l'app installée sur l'iPhone cesse de s'ouvrir après 7 jours ; il suffit de relancer **▶ Run** depuis Xcode pour la renouveler (tes notes SQLite locales sont conservées).
- **Non disponibles sur iOS** : CLIs locaux (`claude`, `agy`, `gemini`, `codex`), serveurs MCP `stdio`, connecteurs fichiers/Git locaux, mise à jour intégrée (passer par Xcode / TestFlight).
- **OAuth Google Drive automatique** : utilise un serveur loopback sur desktop ; pour ce test 7 jours, privilégie **S3/R2** ou **WebDAV** pour synchroniser Mac ↔ iPhone.
- **Rappels en arrière-plan** : iOS suspend la boucle de polling en arrière-plan ; pour des notifications garanties app fermée, une passe dédiée planifiant les `UNCalendarNotificationTrigger` sera nécessaire.
