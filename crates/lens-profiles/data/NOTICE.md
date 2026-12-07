# Bundled lens database

The `.xml` files in `db/` are the lens and camera calibration database of the
lensfun project. immich-edit bundles them for automatic lens corrections.

## Source

Source: [lensfun](https://github.com/lensfun/lensfun)
Path: `data/db`
Revision: `ae7230e47705d2f970df946171b544125c739642`

The files are copied unmodified. Run `update-db.sh <revision>` in the crate root
to replace them with another revision. The weekly `Lens database` workflow does
this for the latest lensfun commit and opens a pull request.

## License

The lensfun database is distributed under the **Creative Commons
Attribution-ShareAlike 3.0** licence (CC-BY-SA-3.0). The full licence text is in
`LICENSE-CC-BY-SA-3.0.txt`. Copyright remains with the lensfun contributors.

- [CC-BY-SA-3.0](https://creativecommons.org/licenses/by-sa/3.0/)
