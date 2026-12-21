#!/usr/bin/env bash
set -euo pipefail

# Installer script for "دروس ليلية / Cours du Soir" on Ubuntu.
# Usage from USB folder containing this script and the .deb file:
#   bash install.sh

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Find the .deb file in the same directory as this script (or parent folder).
DEB_FILE="$(find "$SCRIPT_DIR" -maxdepth 2 -type f -name 'dorous-layliya*.deb' | head -n 1 || true)"
if [ -z "$DEB_FILE" ]; then
  DEB_FILE="$(find "$SCRIPT_DIR" -maxdepth 2 -type f -name '*.deb' | head -n 1 || true)"
fi

if [ -z "$DEB_FILE" ]; then
  echo "لم يتم العثور على ملف .deb بجانب install.sh"
  echo "Fichier .deb introuvable à côté de install.sh"
  exit 1
fi

echo "جاري تثبيت: $(basename "$DEB_FILE") ..."
sudo apt-get update
if ! sudo apt-get install -y "$DEB_FILE"; then
  sudo dpkg -i "$DEB_FILE" || true
  sudo apt-get install -f -y
fi

# Locate Desktop directory using xdg-user-dir (works for Arabic/French/English locales).
if command -v xdg-user-dir >/dev/null 2>&1; then
  DESKTOP_DIR="$(xdg-user-dir DESKTOP)"
else
  DESKTOP_DIR="$HOME/Desktop"
fi
mkdir -p "$DESKTOP_DIR"

DESKTOP_FILE="$DESKTOP_DIR/dorous-layliya.desktop"

cat > "$DESKTOP_FILE" <<'EOF'
[Desktop Entry]
Type=Application
Name=دروس ليلية
Name[fr]=Cours du Soir
Comment=تسيير الدروس الليلية المنزلية
Comment[fr]=Gestion des cours du soir
Exec=env WEBKIT_DISABLE_DMABUF_RENDERER=1 /usr/bin/dorous-layliya
Icon=dorous-layliya
Terminal=false
Categories=Education;Office;
StartupNotify=true
EOF

chmod +x "$DESKTOP_FILE"

# Mark desktop shortcut as trusted on GNOME/Ubuntu so double-click launches directly.
if command -v gio >/dev/null 2>&1; then
  gio set "$DESKTOP_FILE" metadata::trusted true || true
fi

echo "تم التثبيت بنجاح! ستجد أيقونة «دروس ليلية» على سطح المكتب."
echo "Installation terminée ! L'icône « Cours du Soir » est sur le Bureau."
