---
title: 更新
description: 「パッケージ」アプリまたはターミナルから、Rikka とシステム全体を更新します。
---

## 「パッケージ」アプリから

「パッケージ」アプリは、`nix flake update` と同様に flake 全体を更新してリビルドします。
進捗とログは通知と「システム更新」アプリに表示されます。

## ターミナルから

```sh
cd /etc/nixos
sudo nix flake update
sudo nixos-rebuild switch --flake /etc/nixos
```

Rikka だけを更新する場合は、`sudo nix flake update` の代わりに
`sudo nix flake update rikka` を実行します。
