//! OME-XML for an OME-TIFF (P1.19c), after the OME data model's 2016-06 schema and the
//! OME-TIFF specification: the image's name and date, the instrument's objective, the pixels'
//! type, size and physical size, the channels, the TIFF pages they are in, and each plane's
//! time, exposure and stage position.

use crate::dataset::Metadata;
use std::fmt::Write;

/// `text` as an XML attribute's value, or element's text.
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

/// A number as OME's attributes take it: the shortest decimal that reads back as it.
fn number(x: f64) -> String {
    format!("{x}")
}

/// The OME-XML of `metadata`'s dataset, written as one OME-TIFF, `file`, of UUID `uuid`: each
/// frame or plane a page, RGB interleaved in it.
pub fn ome_xml(metadata: &Metadata, file: &str, uuid: &str) -> String {
    let spec = &metadata.spec;
    let frames = metadata.frames.len().max(1);
    let (size_z, size_t) = if spec.z_step_um.is_some() {
        (frames, 1)
    } else {
        (1, frames)
    };
    let channels = spec.channels();
    let kind = if spec.format.bytes_per_sample() == 1 {
        "uint8"
    } else {
        "uint16"
    };
    let mut x = String::new();
    let _ = write!(
        x,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<OME xmlns="http://www.openmicroscopy.org/Schemas/OME/2016-06" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://www.openmicroscopy.org/Schemas/OME/2016-06 http://www.openmicroscopy.org/Schemas/OME/2016-06/ome.xsd" UUID="urn:uuid:{uuid}" Creator="{}">"#,
        escape(&tetera_core::name_and_version())
    );
    // The objective the instrument had fitted, as captures and scans record it.
    let objective = &spec.instrument["instrument"]["objective"];
    let has_objective = objective["magnification"].is_number();
    if has_objective {
        let _ = write!(
            x,
            r#"
  <Instrument ID="Instrument:0">
    <Objective ID="Objective:0:0" Model="{}" NominalMagnification="{}" LensNA="{}"/>
  </Instrument>"#,
            escape(objective["model"].as_str().unwrap_or_default()),
            number(objective["magnification"].as_f64().unwrap_or_default()),
            number(objective["numerical_aperture"].as_f64().unwrap_or_default())
        );
    }
    let mut description = format!("Tetera dataset {}, a {}", metadata.id, spec.kind);
    if let Some(d) = &metadata.derived {
        let _ = write!(
            description,
            ": output `{}` of a recipe run on dataset {}, its provenance's key {}",
            d.output, d.source, d.key
        );
    }
    let _ = write!(
        x,
        r#"
  <Image ID="Image:0" Name="{}">
    <AcquisitionDate>{}</AcquisitionDate>
    <Description>{}</Description>"#,
        escape(&spec.name),
        metadata.created,
        escape(&description)
    );
    if has_objective {
        x.push_str(
            r#"
    <InstrumentRef ID="Instrument:0"/>
    <ObjectiveSettings ID="Objective:0:0"/>"#,
        );
    }
    let _ = write!(
        x,
        r#"
    <Pixels ID="Pixels:0" DimensionOrder="XYCZT" Type="{kind}" SizeX="{}" SizeY="{}" SizeC="{channels}" SizeZ="{size_z}" SizeT="{size_t}" PhysicalSizeX="{}" PhysicalSizeXUnit="µm" PhysicalSizeY="{}" PhysicalSizeYUnit="µm""#,
        spec.width,
        spec.height,
        number(spec.pixel_size_um),
        number(spec.pixel_size_um)
    );
    if let Some(z) = spec.z_step_um {
        let _ = write!(
            x,
            r#" PhysicalSizeZ="{}" PhysicalSizeZUnit="µm""#,
            number(z)
        );
    }
    if spec.z_step_um.is_none() && spec.interval_s > 0.0 {
        let _ = write!(
            x,
            r#" TimeIncrement="{}" TimeIncrementUnit="s""#,
            number(spec.interval_s)
        );
    }
    let _ = write!(x, r#" BigEndian="false" Interleaved="{}">"#, channels > 1);
    let name = match spec.format {
        tetera_core::PixelFormat::Bayer8 { pattern }
        | tetera_core::PixelFormat::Bayer16 { pattern, .. } => {
            format!("raw Bayer {pattern:?}")
        }
        _ if channels == 3 => "RGB".into(),
        _ => "grey".into(),
    };
    let _ = write!(
        x,
        r#"
      <Channel ID="Channel:0:0" Name="{}" SamplesPerPixel="{channels}"/>
      <TiffData IFD="0" PlaneCount="{frames}">
        <UUID FileName="{}">urn:uuid:{uuid}</UUID>
      </TiffData>"#,
        escape(&name),
        escape(file)
    );
    let first = metadata.frames.first().map(|f| f.exposure_start.0);
    for (i, f) in metadata.frames.iter().enumerate() {
        let (z, t) = if spec.z_step_um.is_some() {
            (i, 0)
        } else {
            (0, i)
        };
        let delta = (f.exposure_start.0.saturating_sub(first.unwrap_or(0))) as f64 / 1e9;
        let _ = write!(
            x,
            r#"
      <Plane TheC="0" TheZ="{z}" TheT="{t}" DeltaT="{}" DeltaTUnit="s" ExposureTime="{}" ExposureTimeUnit="s""#,
            number(delta),
            number(f.exposure.as_secs_f64())
        );
        if let Some(p) = f.position {
            let _ = write!(
                x,
                r#" PositionX="{}" PositionXUnit="µm" PositionY="{}" PositionYUnit="µm" PositionZ="{}" PositionZUnit="µm""#,
                number(p.x.um()),
                number(p.y.um()),
                number(p.z.um())
            );
        }
        x.push_str("/>");
    }
    x.push_str(
        r#"
    </Pixels>
  </Image>
</OME>
"#,
    );
    x
}
