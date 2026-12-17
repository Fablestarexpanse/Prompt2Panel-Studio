# Getting Started

## Install

There is no installer; it runs from source. Install Rust from https://rustup.rs and Git from https://git-scm.com, then in a Command Prompt (`cmd`):

```cmd
git clone https://github.com/Fablestarexpanse/Prompt2Panel-Studio.git
cd Prompt2Panel-Studio
launch.bat
```

To install Git and Rust from the same Command Prompt first, run `winget install --id Git.Git -e && winget install --id Rustlang.Rustup -e`, then open a new Command Prompt so `git` and `cargo` are found.

Or double-click `launch.bat` in the Prompt2Panel-Studio folder. The first run builds the app, which takes a few minutes; later runs rebuild only if the code in the folder changed. If a build fails and an earlier one is there, `launch.bat` offers to start the earlier one. Prompt2Panel needs Rust 1.89 or newer: if the build says a newer Rust is needed, run `rustup update`. To update later, close Prompt2Panel and double-click `update.bat`: it pulls the latest source and rebuilds. Prompt2Panel never looks for a new version or installs one by itself.

Your data is kept outside that folder: see [Data and Backup](Data-and-Backup).

## The window

![The Prompt2Panel window](images/window.png)

- **Rail** (far left): the logo, **Comic** and **Workflow** (ComfyUI's own editor), and at the bottom the app menu (☰) and **Settings**.
- **Pages** (left of the page, in Comic): the open comic's pages and chapters, with buttons to add, copy, move and delete pages.
- **Tabs** (top): **Start**, **Style Lab**, **Characters**, **Page**, **Edit**, **Lettering**, **Final proof**, the steps of making a comic, and the **Assistant** button.
- **Page** (middle) and its controls on the right, which change with the tab.

## First comic

[Your First Comic](Your-First-Comic) goes through a whole comic with a picture of each step. In short:

1. In **Start**, press **New comic…** and give it a name (it starts on a one-panel Cover with the title), or **Import script…** to bring in a script you have.
2. In **Style Lab**, pick a workflow, write a test subject and a look, press **Generate test**, and when you like a test press **Use settings for comic**.
3. In **Characters**, make the cast; in **Page**, lay out the panels, put the characters in them and describe each shot.
4. Press **Generate page** in **Page**, fix what needs fixing in **Edit**, letter it in **Lettering**, and approve and export it in **Final proof**.

The [Comic Pages](Comic-Pages) guide goes through each tab. A new library starts with four example characters; they are ordinary files, to edit or delete.

**Settings…** in the app menu (☰ at the bottom of the rail), or the gear under it, gathers the choices in one place: the ComfyUI address, the Assistant with every model server it can reach and their models, the page format a new comic starts on, where your data is kept, backups, and the version you are running. The list down its left side jumps to a section. Under **Assistant**, a server shows the model you chose; **Change model…** lists the rest. It also has:

- **Text size** (Small, Normal, Large, Larger) for the whole window, and **Theme** (Dark or Light): a button each, under **Appearance**.
- **Stop a run after**: a ComfyUI run that takes longer is stopped and taken off ComfyUI's queue. No limit unless you pick one.
- **Give up an answer after**: how long the Assistant waits when its model server sends nothing (10 minutes unless changed).
- **Move data folder…**: see [Data and Backup](Data-and-Backup).

The first start offers a short tour. **Restart tour** in the app menu runs it again.
