#[cfg(any(
    feature = "text",
    feature = "puzzle",
    feature = "jpeg",
    feature = "png",
    feature = "webp"
))]
use crate::error::CaptchaError;

/// Supported raster image output formats.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ImageFormat {
    /// Lossy JPEG encoding with quality in `1..=99` (requires `jpeg` feature, enabled by default).
    Jpeg {
        /// Encoder quality (`1..=99`, recommended `70..=85`).
        quality: u8,
    },
    /// Lossless PNG encoding (requires `png` feature).
    Png,
    /// Modern WebP encoding (requires `webp` feature).
    Webp,
}

impl ImageFormat {
    /// Convenience constructor for [`ImageFormat::Jpeg`] with clamped quality (`1..=99`).
    #[inline]
    pub const fn jpeg(quality: u8) -> Self {
        let clamped = if quality < 1 {
            1
        } else if quality > 99 {
            99
        } else {
            quality
        };
        Self::Jpeg { quality: clamped }
    }

    /// Default JPEG format (`quality = 80`).
    #[inline]
    pub const fn jpeg_default() -> Self {
        Self::Jpeg { quality: 80 }
    }

    /// Returns the MIME type for this image format.
    #[inline]
    pub const fn mime_type(self) -> &'static str {
        match self {
            Self::Jpeg { .. } => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
        }
    }

    /// Returns the Base64 Data URI prefix for this format.
    #[inline]
    pub const fn data_uri_prefix(self) -> &'static str {
        match self {
            Self::Jpeg { .. } => "data:image/jpeg;base64,",
            Self::Png => "data:image/png;base64,",
            Self::Webp => "data:image/webp;base64,",
        }
    }
}

impl Default for ImageFormat {
    fn default() -> Self {
        Self::jpeg_default()
    }
}

#[cfg(any(feature = "text", feature = "puzzle"))]
pub(crate) fn encode_dynamic_image(
    image: &image::DynamicImage,
    format: ImageFormat,
) -> Result<Vec<u8>, CaptchaError> {
    match format {
        ImageFormat::Jpeg { quality } => {
            #[cfg(feature = "jpeg")]
            {
                let q = quality.clamp(1, 99);
                let mut buf = std::io::Cursor::new(Vec::new());
                let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, q);
                let rgb = image.to_rgb8();
                encoder
                    .encode_image(&rgb)
                    .map_err(|e| CaptchaError::Encoding(e.to_string()))?;
                Ok(buf.into_inner())
            }
            #[cfg(not(feature = "jpeg"))]
            {
                let _ = (image, quality);
                Err(CaptchaError::UnsupportedFormat("jpeg"))
            }
        }
        ImageFormat::Png => {
            #[cfg(feature = "png")]
            {
                let mut buf = std::io::Cursor::new(Vec::new());
                image
                    .write_to(&mut buf, image::ImageFormat::Png)
                    .map_err(|e| CaptchaError::Encoding(e.to_string()))?;
                Ok(buf.into_inner())
            }
            #[cfg(not(feature = "png"))]
            {
                let _ = image;
                Err(CaptchaError::UnsupportedFormat("png"))
            }
        }
        ImageFormat::Webp => {
            #[cfg(feature = "webp")]
            {
                let mut buf = std::io::Cursor::new(Vec::new());
                image
                    .write_to(&mut buf, image::ImageFormat::WebP)
                    .map_err(|e| CaptchaError::Encoding(e.to_string()))?;
                Ok(buf.into_inner())
            }
            #[cfg(not(feature = "webp"))]
            {
                let _ = image;
                Err(CaptchaError::UnsupportedFormat("webp"))
            }
        }
    }
}

#[cfg(any(feature = "text", feature = "puzzle"))]
pub(crate) fn encode_data_uri(
    image: &image::DynamicImage,
    format: ImageFormat,
) -> Result<String, CaptchaError> {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    let bytes = encode_dynamic_image(image, format)?;
    Ok(format!(
        "{}{}",
        format.data_uri_prefix(),
        STANDARD.encode(bytes)
    ))
}
