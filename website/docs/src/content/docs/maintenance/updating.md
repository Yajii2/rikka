---
title: Updating
description: Update Rikka and the rest of your system, from the Packages app or a terminal.
---

## From the Packages app

The Packages app updates your whole flake, as `nix flake update` does, and
rebuilds. Progress and logs appear in a notification and in the Updates app.

## From a terminal

```sh
cd /etc/nixos
sudo nix flake update
sudo nixos-rebuild switch --flake /etc/nixos
```

To update only Rikka, run `sudo nix flake update rikka` instead of
`sudo nix flake update`.
