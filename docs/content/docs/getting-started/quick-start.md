+++
title = "Quick Start"
description = "How to start using cls?"
date = 2021-05-01T08:20:00+00:00
updated = 2021-05-01T08:20:00+00:00
draft = false
weight = 20
sort_by = "weight"
template = "docs/page.html"

[extra]
lead = "How to start using cls?"
toc = true
top = false
+++

## Requirements

### Configuration

a standard machine with an OS listed below:

- Windows 10+ x86_64
- current linux distro tested: Fedora 37, Centos 7, Manjaro 22, rocky 9.2
- MacOs 10.7+

### Terminal

Before using `cls` you need to have the adminstrator right and terminal application
like **powershell** or **gnome-terminal**

## Installation

### Pre-compile bin

You can download the last version <https://github.com/cousinbizarre/cls/releases>

#### Windows

- Unzip the folder
- Copy the `cls.exe` file into `C:\program files\Cls`
- Add the path `C:\program files\Cls` to the `PATH` environement variable

#### Linux

- Untar the folder
- Copy the `cls` binary into `/usr/bin`

### From Cargo

**cls** is not published on <https://crates.io/>, the crate named `cls` over
there is an other project. You can install from the git repository.

- Run `cargo install --git https://github.com/cousinbizarre/cls`
- Check `~/.cargo/bin/` is added to path if not add it

## Usage

### Help

Run `cls --help`

### Basic

#### Current directory

Run `cls` to list your current directory.

```bash
$ touch aaa.001.tif aaa.002.tif aaa.003.tif aaa.004.tif aaa.005.tif foo_bar.exr
$ cls
foo_bar.exr
aaa.[001:005].tif
```

#### Specific directory

Run `cls /path/of/directory/` to list a specific directory.

Exemple with the sample set **big** at the root level of the repo

```bash
$ cls ./samples/big/
RenderPass_Pcam_1_[00000:00096].exr
RenderPass_Beauty_1_[00000:00096].exr
RenderPass_IndDiffuse_1_[00000:00096].exr
RenderPass_Ncam_1_[00000:00041,00043:00096].exr
RenderPass_Specular_1_[00000:00096].exr
RenderPass_Id_1_[00000:00096].exr
RenderPass_Occlusion_1_[074].exr
RenderPass_Reflection_1_[00000:00096].exr
RenderPass_SpecularRim_1_[00000:00096].exr
RenderPass_Ncam_1_00042.exr.bkp
RenderPass_DiffuseKey_1_[00000:00096].exr
RenderPass_Diffuse_1_[00000:00096].exr
RenderPass_Occlusion_1_[00000:00073,00075:00096].exr
```
