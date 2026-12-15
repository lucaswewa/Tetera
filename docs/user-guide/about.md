# About

The About tab says what Tetera is, what it runs on, and what it is made of. Look here for the version and build to quote when something goes wrong, for where the data is kept and how much room is left, and for the licences of everything Tetera uses. It changes nothing.

## Its parts

- **Tetera:** the version, the build, how long the server has run, and a link to this guide.
- **Platform:** the system, its kernel, and WSL's version.
- **Compute:** the GPU, or the CPU, and the camera's sensor.
- **Memory and disks:** the memory available, and the room on the data's disks.
- **Licences:** Tetera's own, then those of what it is made of.

## Tetera

- **Version:** Tetera's version.
- **Built from:** the commit the server was built from, its first seven characters linked to its page in the repository, and when it was committed. A build made without its history says *A build without its history: the commit is unknown.*
- **Running for:** how long the server has run, counting each second.
- **The user's guide** links to this guide, in the repository at that commit, or on `main` when the commit is unknown.

## What it runs on

- **Platform:** **System**, the distribution; **Kernel**; and **WSL**, its version, or *Not in WSL*.
- **Compute:** on a GPU, the **GPU**, **The GPU's memory**, and **CUDA**: its compute capability, and the CUDA the driver takes. Without one, **On the CPU** says why, such as *The camera renders on the CPU.* **The camera's sensor** gives its size in pixels.
- **Memory and disks:** **Memory**, how much is available of all there is; then **The data root** and **The scratch root**, each with its free room, its size and its folder. The data root holds the datasets and the settings; the scratch root, raw frame logs and other scratch.

What can't be read is shown as a dash.

## Licences

Tetera is under the MIT licence. Under it, what it is made of:

1. **The server's crates** and **The app's packages,** each counted by licence under *Counted by licence*.
2. Open **Each of the …** to list them all, with each one's name, version and licence.
3. Open **Third-party notices** for the notices that must go with Tetera.

If a list can't be read, it says *They aren't listed: …*, and the other list is still shown.

## What it says

| It says | What it means |
|---|---|
| *The licences can't be read: …* | The server didn't answer; they are read again once it is back. |
| *They aren't listed: …* | One list couldn't be read, such as the app's packages when the app's build has no list of them. |
| *A build without its history: the commit is unknown.* | The server was built from a folder without git's history. |
| *The user's guide is in the source, in docs/user-guide.* | The build doesn't name its repository, so there is no link: the guide is that folder of Tetera's source. |

See also: [Settings](settings.md#system) · [Logging](logging.md) · [Power](power.md) · [The guide](README.md)
