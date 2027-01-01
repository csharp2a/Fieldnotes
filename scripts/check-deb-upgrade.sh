#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 || ! -f "$1" ]]; then
  echo "usage: $0 <Fieldnotes.deb>" >&2
  exit 2
fi

package="$1"
version="$(dpkg-deb -f "$package" Version)"
expected="markdown-notes (<< $version)"
for field in Replaces Conflicts; do
  actual="$(dpkg-deb -f "$package" "$field")"
  if [[ "$actual" != "$expected" ]]; then
    echo "expected DEB $field: $expected; got: ${actual:-<missing>}" >&2
    exit 1
  fi
done

if ! dpkg-deb --contents "$package" | grep -Fq 'usr/share/icons/hicolor/32x32/apps/notes-desktop.png'; then
  echo "expected the Fieldnotes package to retain the legacy shared icon path" >&2
  exit 1
fi

echo "DEB upgrade metadata and legacy icon path verified for $version"
