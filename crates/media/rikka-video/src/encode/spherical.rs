use std::ffi::c_void;

use rikka_ffmpeg::OutputContext;
use rikka_ffmpeg::avcodec::{self, AVCodecParameters, AVPacketSideDataType};
use rikka_ffmpeg::avutil;

use crate::encode::config::{Spherical, SphericalProjection, StereoPacking};
use crate::error::{Error, Result};

const QUARTER_BOUND: u32 = 0x4000_0000;

pub(crate) fn describe(output: &OutputContext, stream: usize, spherical: Spherical) -> Result<()> {
    if matches!(output.format_name().to_bytes(), b"mov" | b"ipod") {
        return Err(Error::Unsupported(
            "spherical video needs an MP4 or Matroska file".into(),
        ));
    }
    unsafe {
        (*output.as_ptr()).strict_std_compliance = avcodec::FF_COMPLIANCE_UNOFFICIAL;
        let parameters = (*(*(*output.as_ptr()).streams.add(stream))).codecpar;
        let mut size = 0;
        let mapping = avutil::av_spherical_alloc(&mut size);
        if mapping.is_null() {
            return Err(Error::Unsupported("av_spherical_alloc failed".into()));
        }
        let crop = match spherical.projection {
            SphericalProjection::Equirectangular => 0,
            SphericalProjection::HalfEquirectangular => QUARTER_BOUND,
        };
        (*mapping).projection = match spherical.projection {
            SphericalProjection::Equirectangular => avutil::AV_SPHERICAL_EQUIRECTANGULAR,
            SphericalProjection::HalfEquirectangular => avutil::AV_SPHERICAL_EQUIRECTANGULAR_TILE,
        };
        (*mapping).bound_left = crop;
        (*mapping).bound_right = crop;
        attach(
            parameters,
            avcodec::AV_PKT_DATA_SPHERICAL,
            mapping.cast(),
            size,
        )?;
        let packing = match spherical.stereo {
            StereoPacking::Mono => return Ok(()),
            StereoPacking::TopBottom => avutil::AV_STEREO3D_TOPBOTTOM,
            StereoPacking::SideBySide => avutil::AV_STEREO3D_SIDEBYSIDE,
        };
        let mut size = 0;
        let stereo = avutil::av_stereo3d_alloc_size(&mut size);
        if stereo.is_null() {
            return Err(Error::Unsupported("av_stereo3d_alloc_size failed".into()));
        }
        (*stereo).r#type = packing;
        (*stereo).view = avutil::AV_STEREO3D_VIEW_PACKED;
        (*stereo).primary_eye = avutil::AV_PRIMARY_EYE_NONE;
        attach(
            parameters,
            avcodec::AV_PKT_DATA_STEREO3D,
            stereo.cast(),
            size,
        )
    }
}

unsafe fn attach(
    parameters: *mut AVCodecParameters,
    kind: AVPacketSideDataType,
    data: *mut c_void,
    size: usize,
) -> Result<()> {
    let added = unsafe {
        avcodec::av_packet_side_data_add(
            &raw mut (*parameters).coded_side_data,
            &raw mut (*parameters).nb_coded_side_data,
            kind,
            data,
            size,
            0,
        )
    };
    match added.is_null() {
        true => {
            unsafe { avutil::av_free(data) };
            Err(Error::Unsupported(
                "av_packet_side_data_add failed for spherical video".into(),
            ))
        }
        false => Ok(()),
    }
}
