---
title: 更新
description: 在「软件包」应用或终端中更新 Rikka 及系统其余部分。
---

## 在「软件包」应用中

「软件包」应用会更新整个 flake（相当于运行 `nix flake update`）并重新构建。
进度和日志会显示在通知以及「系统更新」应用中。

## 在终端中

```sh
cd /etc/nixos
sudo nix flake update
sudo nixos-rebuild switch --flake /etc/nixos
```

如果只想更新 Rikka，请用 `sudo nix flake update rikka` 代替 `sudo nix flake update`。
