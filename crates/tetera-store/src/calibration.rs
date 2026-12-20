//! Calibration sets (P1.18c, ADR-0023): each objective's, in versions, in the data root's
//! `tetera.db` beside the datasets' index, the masters as files under `calibration/`.
//!
//! A version holds up to four parts, each with when and how it was measured: master darks,
//! each for its mode, binning, exposure and gain; a master flat, less its dark; the geometry,
//! the pixel at the sample and the camera's rotation; and the colour, white balance and a
//! colour matrix. Each routine's result makes the objective's next version, numbered from 1,
//! its other parts the version before's; a version never changes once written. The current
//! version is the newest, unless another is chosen.
//!
//! A master is its samples, little-endian 16-bit, row by row, its layout in the version's
//! JSON; a part kept from a version before keeps its file in the version that measured it.

use rusqlite::{Connection, OptionalExtension, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tetera_core::frame::format::{BayerPattern, Binning};
use tetera_core::{Error, Result, UtcTime};
use tetera_imaging::{DarkLibrary, MasterDark, Mosaic, MosaicLayout};

/// The masters' folder in the data root.
pub const CALIBRATION: &str = "calibration";

fn sql(e: rusqlite::Error) -> Error {
    Error::internal(format!("the calibration sets: {e}"))
}

fn io(path: &Path, e: std::io::Error) -> Error {
    Error::internal(format!("{}: {e}", path.display()))
}

/// When and how a part was measured.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Measured {
    /// When.
    pub at: UtcTime,
    /// The version that measured it.
    pub version: u32,
    /// What its routine found, as it said.
    pub report: serde_json::Value,
}

/// A master's file and layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MasterFile {
    /// Its sites in a row.
    pub width: u32,
    /// Its rows.
    pub height: u32,
    /// Its first 2 × 2 tile.
    pub pattern: BayerPattern,
    /// Its significant bits.
    pub significant_bits: u8,
    /// The version whose folder holds it.
    pub version: u32,
    /// Its number in that folder.
    pub number: u32,
}

impl MasterFile {
    fn layout(&self) -> MosaicLayout {
        MosaicLayout {
            width: self.width,
            height: self.height,
            pattern: self.pattern,
            significant_bits: self.significant_bits,
        }
    }

    fn path(&self, folder: &Path) -> PathBuf {
        folder
            .join(self.version.to_string())
            .join(format!("master-{}.raw", self.number))
    }
}

/// A master dark in a set: the camera's configuration it matches, and its file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DarkPart {
    /// Its exposure, ms.
    pub exposure_ms: f64,
    /// Its gain.
    pub gain: f64,
    /// Its mode.
    pub mode: u32,
    /// Its binning.
    pub binning: Binning,
    /// Its file.
    pub file: MasterFile,
    /// How it was measured.
    pub measured: Measured,
}

/// A master flat in a set, less its dark.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlatPart {
    /// Its file.
    pub file: MasterFile,
    /// How it was measured.
    pub measured: Measured,
}

/// The camera against the stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GeometryPart {
    /// A sensor pixel at the sample, µm, unbinned.
    pub pixel_um: f64,
    /// The sensor's rows against the stage's x axis, degrees, counterclockwise.
    pub angle_deg: f64,
    /// The camera-to-stage affine, row by row, µm a sensor pixel from the sensor's middle.
    pub camera_to_stage: [[f64; 2]; 2],
    /// The checkerboard the pixel was found on, without moves (P5.04b): the angle is then 0
    /// and the affine the pixel's, as without a geometry, the camera's rotation against the
    /// stage not measured. None where the stage's moves found them, and in sets before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkerboard: Option<CheckerboardPart>,
    /// How it was measured.
    pub measured: Measured,
}

/// The checkerboard a pixel was found on (P5.04b).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CheckerboardPart {
    /// The side of one of its squares, µm.
    pub pitch_um: f64,
    /// Its two diagonals' periods, the frame's pixels.
    pub periods_px: [f64; 2],
    /// Its squares' edges against the sensor's rows, degrees, from +x towards +y.
    pub board_angle_deg: f64,
}

/// White balance and the colour matrix.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ColourPart {
    /// Red's, green's and blue's gains.
    pub white_balance: [f64; 3],
    /// The matrix from the white-balanced colours to linear sRGB, row by row.
    pub ccm: [[f64; 3]; 3],
    /// Its mean error over the chart, ΔE00.
    pub error: f64,
    /// How it was measured.
    pub measured: Measured,
}

/// One version of an objective's calibration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CalibrationSet {
    /// The objective's name in the catalogue.
    pub objective: String,
    /// The version, from 1.
    pub version: u32,
    /// When it was made.
    pub created: UtcTime,
    /// Its master darks.
    pub darks: Vec<DarkPart>,
    /// Its master flat.
    pub flat: Option<FlatPart>,
    /// The camera against the stage.
    pub geometry: Option<GeometryPart>,
    /// White balance and the colour matrix.
    pub colour: Option<ColourPart>,
}

/// What a routine found, to make a version of.
#[derive(Debug, Clone)]
pub enum Measurement {
    /// Master darks, each with its report: each replaces the set's for its configuration.
    Darks(Vec<(MasterDark, serde_json::Value)>),
    /// A master flat, less its dark, and its report.
    Flat(Mosaic, serde_json::Value),
    /// The pixel and the rotation, and the report.
    Geometry {
        /// A sensor pixel at the sample, µm, unbinned.
        pixel_um: f64,
        /// The angle, degrees.
        angle_deg: f64,
        /// The camera-to-stage affine.
        camera_to_stage: [[f64; 2]; 2],
        /// The checkerboard, where the pixel was found on one (P5.04b).
        checkerboard: Option<CheckerboardPart>,
        /// What the routine said.
        report: serde_json::Value,
    },
    /// White balance and the CCM, their error, and the report.
    Colour {
        /// The gains.
        white_balance: [f64; 3],
        /// The matrix.
        ccm: [[f64; 3]; 3],
        /// The mean ΔE00.
        error: f64,
        /// What the routine said.
        report: serde_json::Value,
    },
}

/// A set's masters, read.
#[derive(Debug, Clone, PartialEq)]
pub struct Masters {
    /// The darks.
    pub darks: DarkLibrary,
    /// The flat, less its dark.
    pub flat: Option<Mosaic>,
}

/// The calibration sets.
#[derive(Debug)]
pub struct Calibrations {
    db: Mutex<Connection>,
    folder: PathBuf,
}

impl Calibrations {
    /// The sets in the data root `root`: `database` the SQLite file, the masters under
    /// `calibration/`.
    pub fn open(root: &Path, database: &Path) -> Result<Self> {
        let folder = root.join(CALIBRATION);
        std::fs::create_dir_all(&folder).map_err(|e| io(&folder, e))?;
        let db = Connection::open(database).map_err(sql)?;
        db.busy_timeout(Duration::from_secs(5)).map_err(sql)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS calibration_sets (
                 objective TEXT NOT NULL,
                 version INTEGER NOT NULL,
                 created INTEGER NOT NULL,
                 parts TEXT NOT NULL,
                 PRIMARY KEY (objective, version)
             );
             CREATE TABLE IF NOT EXISTS calibration_chosen (
                 objective TEXT PRIMARY KEY,
                 version INTEGER NOT NULL
             );",
        )
        .map_err(sql)?;
        Ok(Self {
            db: Mutex::new(db),
            folder,
        })
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Every set of `objective`, or of every objective, oldest first.
    pub fn sets(&self, objective: Option<&str>) -> Result<Vec<CalibrationSet>> {
        let db = self.db();
        let mut q = db
            .prepare(
                "SELECT parts FROM calibration_sets WHERE ?1 IS NULL OR objective = ?1
                 ORDER BY objective, version",
            )
            .map_err(sql)?;
        let rows = q
            .query_map(params![objective], |r| r.get::<_, String>(0))
            .map_err(sql)?;
        rows.map(|r| parse(&r.map_err(sql)?)).collect()
    }

    /// `objective`'s version `version`.
    pub fn set(&self, objective: &str, version: u32) -> Result<CalibrationSet> {
        let parts: Option<String> = self
            .db()
            .query_row(
                "SELECT parts FROM calibration_sets WHERE objective = ?1 AND version = ?2",
                params![objective, version],
                |r| r.get(0),
            )
            .optional()
            .map_err(sql)?;
        parts.map_or_else(
            || {
                Err(Error::not_found(format!(
                    "{objective} has no calibration version {version}"
                )))
            },
            |p| parse(&p),
        )
    }

    /// `objective`'s current version: the one chosen, or else the newest; none before its
    /// first.
    pub fn current(&self, objective: &str) -> Result<Option<CalibrationSet>> {
        let chosen: Option<u32> = self
            .db()
            .query_row(
                "SELECT version FROM calibration_chosen WHERE objective = ?1",
                params![objective],
                |r| r.get(0),
            )
            .optional()
            .map_err(sql)?;
        match chosen {
            Some(v) => self.set(objective, v).map(Some),
            None => Ok(self.sets(Some(objective))?.pop()),
        }
    }

    /// Chooses `objective`'s version `version` as its current one, or the newest again with
    /// `None`.
    pub fn choose(&self, objective: &str, version: Option<u32>) -> Result<Option<CalibrationSet>> {
        match version {
            Some(v) => {
                let set = self.set(objective, v)?;
                self.db()
                    .execute(
                        "INSERT INTO calibration_chosen (objective, version) VALUES (?1, ?2)
                         ON CONFLICT (objective) DO UPDATE SET version = excluded.version",
                        params![objective, v],
                    )
                    .map_err(sql)?;
                Ok(Some(set))
            }
            None => {
                self.db()
                    .execute(
                        "DELETE FROM calibration_chosen WHERE objective = ?1",
                        params![objective],
                    )
                    .map_err(sql)?;
                self.current(objective)
            }
        }
    }

    /// `objective`'s next version, from `measurement` and the newest version's other parts.
    /// The new version is current, unless an older one is chosen: choosing is undone.
    pub fn record(&self, objective: &str, measurement: Measurement) -> Result<CalibrationSet> {
        check_objective(objective)?;
        let newest = self.sets(Some(objective))?.pop();
        let version = newest.as_ref().map_or(1, |s| s.version + 1);
        let at = UtcTime::now();
        let mut set = newest.unwrap_or_else(|| CalibrationSet {
            objective: objective.to_string(),
            version,
            created: at,
            darks: Vec::new(),
            flat: None,
            geometry: None,
            colour: None,
        });
        set.version = version;
        set.created = at;
        let folder = self.folder.join(objective);
        let dir = folder.join(version.to_string());
        std::fs::create_dir_all(&dir).map_err(|e| io(&dir, e))?;
        let measured = |report: serde_json::Value| Measured {
            at,
            version,
            report,
        };
        let mut number = 0;
        let mut write = |mosaic: &Mosaic| -> Result<MasterFile> {
            let layout = mosaic.layout();
            let file = MasterFile {
                width: layout.width,
                height: layout.height,
                pattern: layout.pattern,
                significant_bits: layout.significant_bits,
                version,
                number,
            };
            number += 1;
            let bytes: Vec<u8> = mosaic
                .sites()
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect();
            let path = file.path(&folder);
            std::fs::write(&path, bytes).map_err(|e| io(&path, e))?;
            Ok(file)
        };
        match measurement {
            Measurement::Darks(darks) => {
                for (dark, report) in darks {
                    let exposure_ms = dark.exposure.as_secs_f64() * 1e3;
                    // A dark replaces one it would be chosen in place of: the same mode,
                    // binning, gain and bits (P3.09a), and an exposure within tolerance.
                    let bits = dark.mosaic.layout().significant_bits;
                    set.darks.retain(|d| {
                        (d.mode, d.binning, d.gain, d.file.significant_bits)
                            != (dark.mode, dark.binning, dark.gain, bits)
                            || (d.exposure_ms - exposure_ms).abs()
                                > DarkLibrary::EXPOSURE_TOLERANCE * exposure_ms
                    });
                    set.darks.push(DarkPart {
                        exposure_ms,
                        gain: dark.gain,
                        mode: dark.mode,
                        binning: dark.binning,
                        file: write(&dark.mosaic)?,
                        measured: measured(report),
                    });
                }
            }
            Measurement::Flat(master, report) => {
                set.flat = Some(FlatPart {
                    file: write(&master)?,
                    measured: measured(report),
                });
            }
            Measurement::Geometry {
                pixel_um,
                angle_deg,
                camera_to_stage,
                checkerboard,
                report,
            } => {
                set.geometry = Some(GeometryPart {
                    pixel_um,
                    angle_deg,
                    camera_to_stage,
                    checkerboard,
                    measured: measured(report),
                });
            }
            Measurement::Colour {
                white_balance,
                ccm,
                error,
                report,
            } => {
                set.colour = Some(ColourPart {
                    white_balance,
                    ccm,
                    error,
                    measured: measured(report),
                });
            }
        }
        let parts = serde_json::to_string(&set)
            .map_err(|e| Error::internal(format!("a calibration set to JSON: {e}")))?;
        let db = self.db();
        db.execute(
            "INSERT INTO calibration_sets (objective, version, created, parts) VALUES (?1, ?2, ?3, ?4)",
            params![objective, version, at.unix_nanos(), parts],
        )
        .map_err(sql)?;
        db.execute(
            "DELETE FROM calibration_chosen WHERE objective = ?1",
            params![objective],
        )
        .map_err(sql)?;
        Ok(set)
    }

    /// `set`'s masters, read from their files.
    pub fn masters(&self, set: &CalibrationSet) -> Result<Masters> {
        let folder = self.folder.join(&set.objective);
        let read = |file: &MasterFile| -> Result<Mosaic> {
            let path = file.path(&folder);
            let bytes = std::fs::read(&path).map_err(|e| io(&path, e))?;
            let sites = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| u16::from_le_bytes(*b))
                .collect();
            Mosaic::new(file.layout(), sites).map_err(|e| e.context(path.display().to_string()))
        };
        let darks = set
            .darks
            .iter()
            .map(|d| {
                Ok(MasterDark {
                    exposure: Duration::from_secs_f64(d.exposure_ms / 1e3),
                    gain: d.gain,
                    mode: d.mode,
                    binning: d.binning,
                    mosaic: read(&d.file)?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Masters {
            darks: DarkLibrary::new(darks),
            flat: set.flat.as_ref().map(|f| read(&f.file)).transpose()?,
        })
    }
}

/// Whether `name` makes an objective's folder: 1 to 64 letters, digits, dots, dashes or
/// underscores, not beginning with a dot.
fn check_objective(name: &str) -> Result<()> {
    let fine = (1..=64).contains(&name.len())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
        && !name.starts_with('.');
    if fine {
        Ok(())
    } else {
        Err(Error::invalid_argument(format!(
            "an objective's calibration under {name:?}: 1 to 64 letters, digits, dots, dashes or underscores, not beginning with a dot"
        )))
    }
}

fn parse(parts: &str) -> Result<CalibrationSet> {
    serde_json::from_str(parts)
        .map_err(|e| Error::internal(format!("a calibration set's JSON: {e}")))
}

#[cfg(test)]
mod tests;
