//! Catálogo de formatos de saída do ImageMagick (`uimageformats.pas`).

use std::collections::HashMap;
use std::path::Path;

pub const G_SEMPERDA: &str = "Sem perda";
pub const G_COMPERDA: &str = "Com perda";
pub const G_CAMADAS: &str = "Camadas";
pub const G_DOCUMENTO: &str = "Documento";
pub const G_VETORIAL: &str = "Vetorial";
pub const G_CINEMA: &str = "Cinema e HDR";
pub const G_TEXTURA: &str = "Texturas e 3D";
pub const G_CIENTIF: &str = "Cientifico";
pub const G_FAX: &str = "Fax";
pub const G_BRUTO: &str = "Amostras brutas";
pub const G_TEXTO: &str = "Texto";
pub const G_LEGADO: &str = "Legado";

pub const R_QUALIDADE: u16 = 1 << 0;
pub const R_COMPRESSAO: u16 = 1 << 1;
pub const R_REDIMENSIONAR: u16 = 1 << 2;
pub const R_ALPHA: u16 = 1 << 3;
pub const R_TRANSPARENCIA: u16 = 1 << 4;
pub const R_CORES: u16 = 1 << 5;
pub const R_ANIMACAO: u16 = 1 << 6;
pub const R_PROGRESSIVO: u16 = 1 << 7;
pub const R_MULTIPAGINA: u16 = 1 << 8;
pub const R_PERDA_TOTAL: u16 = 1 << 9;
pub const R_CAMADAS: u16 = 1 << 10;
pub const R_LINEAR: u16 = 1 << 11;

const SO_REDIM: u16 = R_REDIMENSIONAR;
const REDIM_ALFA: u16 = R_REDIMENSIONAR | R_ALPHA | R_TRANSPARENCIA;
const COM_PERDA: u16 = R_QUALIDADE | R_REDIMENSIONAR | R_CORES | R_PROGRESSIVO;
const WEB: u16 =
  R_QUALIDADE | R_REDIMENSIONAR | R_ALPHA | R_TRANSPARENCIA | R_CORES | R_ANIMACAO | R_PERDA_TOTAL;
const PNG_SET: u16 = R_QUALIDADE
  | R_COMPRESSAO
  | R_REDIMENSIONAR
  | R_ALPHA
  | R_TRANSPARENCIA
  | R_CORES
  | R_ANIMACAO
  | R_PERDA_TOTAL;
const TIFF_SET: u16 = R_QUALIDADE
  | R_COMPRESSAO
  | R_REDIMENSIONAR
  | R_ALPHA
  | R_TRANSPARENCIA
  | R_CORES
  | R_MULTIPAGINA;
const CAMADAS_SET: u16 =
  R_COMPRESSAO | R_REDIMENSIONAR | R_ALPHA | R_TRANSPARENCIA | R_CORES | R_CAMADAS | R_MULTIPAGINA;
const HDR_SET: u16 = R_COMPRESSAO | R_REDIMENSIONAR | R_ALPHA | R_TRANSPARENCIA | R_LINEAR;
const DOCUMENTO_SET: u16 =
  R_QUALIDADE | R_REDIMENSIONAR | R_ALPHA | R_TRANSPARENCIA | R_CORES | R_MULTIPAGINA;
const VETORIAL_SET: u16 = R_REDIMENSIONAR | R_COMPRESSAO | R_ALPHA | R_TRANSPARENCIA;
const BRUTO_SET: u16 = R_REDIMENSIONAR | R_LINEAR;

const S1: u16 = R_QUALIDADE | R_REDIMENSIONAR | R_ALPHA | R_TRANSPARENCIA | R_PERDA_TOTAL;
const S2: u16 = R_REDIMENSIONAR | R_ALPHA | R_TRANSPARENCIA | R_MULTIPAGINA;
const S3: u16 = R_REDIMENSIONAR | R_ALPHA | R_TRANSPARENCIA | R_PERDA_TOTAL;
const S4: u16 = R_REDIMENSIONAR
  | R_ALPHA
  | R_TRANSPARENCIA
  | R_CORES
  | R_ANIMACAO
  | R_MULTIPAGINA
  | R_CAMADAS
  | R_LINEAR;
const S5: u16 = R_QUALIDADE | R_REDIMENSIONAR | R_ALPHA | R_TRANSPARENCIA | R_CORES | R_ANIMACAO;
const S6: u16 = R_QUALIDADE | R_REDIMENSIONAR | R_ALPHA | R_TRANSPARENCIA | R_CORES;
const S7: u16 = R_QUALIDADE | R_REDIMENSIONAR | R_ALPHA | R_TRANSPARENCIA | R_CORES | R_MULTIPAGINA;
const S8: u16 = R_REDIMENSIONAR | R_ALPHA | R_TRANSPARENCIA | R_LINEAR;
const S9: u16 = R_COMPRESSAO | R_REDIMENSIONAR | R_ALPHA | R_TRANSPARENCIA;
const S10: u16 = R_COMPRESSAO | R_REDIMENSIONAR;
const S11: u16 = R_COMPRESSAO | R_REDIMENSIONAR | R_ALPHA;
const S12: u16 = R_REDIMENSIONAR | R_LINEAR;

#[derive(Debug, Clone, Copy)]
pub struct FormatoImagem {
  pub chave: &'static str,
  pub rotulo: &'static str,
  pub grupo: &'static str,
  pub observacao: &'static str,
  pub recursos: u16,
}

/// `CATALOGO[0..141]` na ordem exata do Pascal.
pub const CATALOGO: [FormatoImagem; 142] = [
  FormatoImagem {
    chave: "png",
    rotulo: "PNG",
    grupo: G_SEMPERDA,
    observacao: "Padrao da web; alpha de verdade, ate 16 bits por canal",
    recursos: PNG_SET,
  },
  FormatoImagem {
    chave: "png00",
    rotulo: "PNG00",
    grupo: G_SEMPERDA,
    observacao: "PNG que herda profundidade e tipo de cor da original",
    recursos: PNG_SET,
  },
  FormatoImagem {
    chave: "png32",
    rotulo: "PNG32",
    grupo: G_SEMPERDA,
    observacao: "PNG RGBA de 32 bits, com ou sem transparencia",
    recursos: PNG_SET,
  },
  FormatoImagem {
    chave: "png24",
    rotulo: "PNG24",
    grupo: G_SEMPERDA,
    observacao: "PNG RGB opaco de 24 bits",
    recursos: PNG_SET,
  },
  FormatoImagem {
    chave: "png8",
    rotulo: "PNG8",
    grupo: G_SEMPERDA,
    observacao: "PNG indexado de 8 bits, no maximo 256 cores",
    recursos: PNG_SET,
  },
  FormatoImagem {
    chave: "png48",
    rotulo: "PNG48",
    grupo: G_SEMPERDA,
    observacao: "PNG RGB de 48 bits, 16 por canal",
    recursos: PNG_SET,
  },
  FormatoImagem {
    chave: "png64",
    rotulo: "PNG64",
    grupo: G_SEMPERDA,
    observacao: "PNG RGBA de 64 bits, 16 por canal",
    recursos: PNG_SET,
  },
  FormatoImagem {
    chave: "qoi",
    rotulo: "QOI",
    grupo: G_SEMPERDA,
    observacao: "Muito rapido, sem perda, com alpha intacto",
    recursos: S1,
  },
  FormatoImagem {
    chave: "tiff",
    rotulo: "TIFF",
    grupo: G_SEMPERDA,
    observacao: "Paginas multiplas, ate 32 bits e varios compressores",
    recursos: TIFF_SET,
  },
  FormatoImagem {
    chave: "tiff64",
    rotulo: "TIFF64",
    grupo: G_SEMPERDA,
    observacao: "TIFF com inteiros de 64 bits, para dados grandes",
    recursos: TIFF_SET,
  },
  FormatoImagem {
    chave: "ptif",
    rotulo: "TIFF piramidal",
    grupo: G_SEMPERDA,
    observacao: "TIFF com varias copias em resolucoes menores",
    recursos: TIFF_SET,
  },
  FormatoImagem {
    chave: "apng",
    rotulo: "APNG",
    grupo: G_SEMPERDA,
    observacao: "PNG animado; sem perda e com canal alfa",
    recursos: PNG_SET,
  },
  FormatoImagem {
    chave: "mng",
    rotulo: "MNG",
    grupo: G_SEMPERDA,
    observacao: "Varias imagens em um PNG; base do APNG",
    recursos: PNG_SET,
  },
  FormatoImagem {
    chave: "jng",
    rotulo: "JNG",
    grupo: G_SEMPERDA,
    observacao: "JPEG dentro de um container PNG transparente",
    recursos: PNG_SET,
  },
  FormatoImagem {
    chave: "bmp",
    rotulo: "BMP",
    grupo: G_SEMPERDA,
    observacao: "Bitmap do Windows, versao 4; sem compressao nem alpha",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "bmp3",
    rotulo: "BMP3",
    grupo: G_SEMPERDA,
    observacao: "Bitmap do Windows, versao 3, lido por todo mundo",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "bmp2",
    rotulo: "BMP2",
    grupo: G_SEMPERDA,
    observacao: "Bitmap do Windows, versao 2, a mais antiga",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "dib",
    rotulo: "DIB",
    grupo: G_SEMPERDA,
    observacao: "BMP sem o cabecalho, para embutir em outros formatos",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "tga",
    rotulo: "TGA",
    grupo: G_SEMPERDA,
    observacao: "Truevision Targa; usada em texturas 3D",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "icb",
    rotulo: "ICB",
    grupo: G_SEMPERDA,
    observacao: "Variante antiga do Targa",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "vda",
    rotulo: "VDA",
    grupo: G_SEMPERDA,
    observacao: "Variante do Targa para video",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "vst",
    rotulo: "VST",
    grupo: G_SEMPERDA,
    observacao: "Variante do Targa",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "ico",
    rotulo: "ICO",
    grupo: G_SEMPERDA,
    observacao: "Icone do Windows com varios tamanhos no mesmo arquivo",
    recursos: S2,
  },
  FormatoImagem {
    chave: "cur",
    rotulo: "CUR",
    grupo: G_SEMPERDA,
    observacao: "Cursor do Windows, como o ICO",
    recursos: S2,
  },
  FormatoImagem {
    chave: "icon",
    rotulo: "ICON",
    grupo: G_SEMPERDA,
    observacao: "Nome alternativo do formato ICO",
    recursos: S2,
  },
  FormatoImagem {
    chave: "farbfeld",
    rotulo: "Farbfeld",
    grupo: G_SEMPERDA,
    observacao: "Sem perda, 16 bits por canal; simples e rapido",
    recursos: S3,
  },
  FormatoImagem {
    chave: "ff",
    rotulo: "FF",
    grupo: G_SEMPERDA,
    observacao: "Nome curto do Farbfeld",
    recursos: S3,
  },
  FormatoImagem {
    chave: "pcx",
    rotulo: "PCX",
    grupo: G_SEMPERDA,
    observacao: "ZSoft Paintbrush; o primeiro formato de disquete",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "dcx",
    rotulo: "DCX",
    grupo: G_SEMPERDA,
    observacao: "PCX com varias paginas no mesmo arquivo",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "sgi",
    rotulo: "SGI",
    grupo: G_SEMPERDA,
    observacao: "Irix RGB, ainda comum em efeitos",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "sun",
    rotulo: "SUN",
    grupo: G_SEMPERDA,
    observacao: "SUN Rasterfile, dos anos 90",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "ras",
    rotulo: "RAS",
    grupo: G_SEMPERDA,
    observacao: "Rasterfile do SunOS",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "viff",
    rotulo: "VIFF",
    grupo: G_SEMPERDA,
    observacao: "Khoros Visualization, da epoca do SGI",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "xv",
    rotulo: "XV",
    grupo: G_SEMPERDA,
    observacao: "Formato de thumbnails do Xv",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "miff",
    rotulo: "MIFF",
    grupo: G_SEMPERDA,
    observacao: "Formato nativo do ImageMagick; guarda todos os metadados",
    recursos: S4,
  },
  FormatoImagem {
    chave: "mpc",
    rotulo: "MPC",
    grupo: G_SEMPERDA,
    observacao: "Cache de pixels do ImageMagick; gera um .cache junto",
    recursos: S4,
  },
  FormatoImagem {
    chave: "jpeg",
    rotulo: "JPEG",
    grupo: G_COMPERDA,
    observacao: "Universal; sem transparencia, com subamostragem 4:2:0",
    recursos: COM_PERDA,
  },
  FormatoImagem {
    chave: "jpg",
    rotulo: "JPG",
    grupo: G_COMPERDA,
    observacao: "Extensao alternativa do JPEG",
    recursos: COM_PERDA,
  },
  FormatoImagem {
    chave: "jpe",
    rotulo: "JPE",
    grupo: G_COMPERDA,
    observacao: "Extensao antiga do JPEG",
    recursos: COM_PERDA,
  },
  FormatoImagem {
    chave: "pjpeg",
    rotulo: "PJPEG",
    grupo: G_COMPERDA,
    observacao: "JPEG com cabecalho progressivo marcado",
    recursos: COM_PERDA,
  },
  FormatoImagem {
    chave: "jps",
    rotulo: "JPS",
    grupo: G_COMPERDA,
    observacao: "JPEG para fluxos de impressao",
    recursos: COM_PERDA,
  },
  FormatoImagem {
    chave: "webp",
    rotulo: "WebP",
    grupo: G_COMPERDA,
    observacao: "Leve, com alpha e animado; bom para previa",
    recursos: WEB,
  },
  FormatoImagem {
    chave: "avif",
    rotulo: "AVIF",
    grupo: G_COMPERDA,
    observacao: "Compressao forte; guarda alpha e varios quadros",
    recursos: WEB,
  },
  FormatoImagem {
    chave: "heic",
    rotulo: "HEIC",
    grupo: G_COMPERDA,
    observacao: "Formato de camera; qualidade 100 grava sem perda",
    recursos: WEB,
  },
  FormatoImagem {
    chave: "jxl",
    rotulo: "JPEG XL",
    grupo: G_COMPERDA,
    observacao: "Sucessor do JPEG, com alpha, animado e sem perda",
    recursos: WEB,
  },
  FormatoImagem {
    chave: "gif",
    rotulo: "GIF",
    grupo: G_COMPERDA,
    observacao: "Ate 256 cores; transparencia de 1 bit e animacao",
    recursos: S5,
  },
  FormatoImagem {
    chave: "gif87",
    rotulo: "GIF87",
    grupo: G_COMPERDA,
    observacao: "A versao antiga do GIF, de 1987",
    recursos: S5,
  },
  FormatoImagem {
    chave: "jp2",
    rotulo: "JPEG 2000",
    grupo: G_COMPERDA,
    observacao: "Qualidade 100 grava sem perda; bom para masters",
    recursos: S6,
  },
  FormatoImagem {
    chave: "jpm",
    rotulo: "JPM",
    grupo: G_COMPERDA,
    observacao: "JPEG 2000 com varias paginas",
    recursos: S7,
  },
  FormatoImagem {
    chave: "j2k",
    rotulo: "J2K",
    grupo: G_COMPERDA,
    observacao: "Fluxo de codigo do JPEG 2000",
    recursos: S6,
  },
  FormatoImagem {
    chave: "j2c",
    rotulo: "J2C",
    grupo: G_COMPERDA,
    observacao: "Fluxo de codigo do JPEG 2000",
    recursos: S6,
  },
  FormatoImagem {
    chave: "psd",
    rotulo: "Photoshop",
    grupo: G_CAMADAS,
    observacao: "Preserva camadas, para editar depois",
    recursos: CAMADAS_SET,
  },
  FormatoImagem {
    chave: "psb",
    rotulo: "Photoshop grande",
    grupo: G_CAMADAS,
    observacao: "O PSD para arquivos acima de 2 GB",
    recursos: CAMADAS_SET,
  },
  FormatoImagem {
    chave: "pdf",
    rotulo: "PDF",
    grupo: G_DOCUMENTO,
    observacao: "Documento com miniatura embutida",
    recursos: DOCUMENTO_SET,
  },
  FormatoImagem {
    chave: "pdfa",
    rotulo: "PDF/A",
    grupo: G_DOCUMENTO,
    observacao: "PDF de arquivo, para guardar por muito tempo",
    recursos: DOCUMENTO_SET,
  },
  FormatoImagem {
    chave: "ps",
    rotulo: "PostScript",
    grupo: G_DOCUMENTO,
    observacao: "PostScript com varias paginas",
    recursos: DOCUMENTO_SET,
  },
  FormatoImagem {
    chave: "ps2",
    rotulo: "PostScript L2",
    grupo: G_DOCUMENTO,
    observacao: "PostScript nivel II",
    recursos: DOCUMENTO_SET,
  },
  FormatoImagem {
    chave: "ps3",
    rotulo: "PostScript L3",
    grupo: G_DOCUMENTO,
    observacao: "PostScript nivel III, com compressao",
    recursos: DOCUMENTO_SET,
  },
  FormatoImagem {
    chave: "eps",
    rotulo: "EPS",
    grupo: G_DOCUMENTO,
    observacao: "EPS com miniatura; precisa de Ghostscript para ler",
    recursos: DOCUMENTO_SET,
  },
  FormatoImagem {
    chave: "epsf",
    rotulo: "EPSF",
    grupo: G_DOCUMENTO,
    observacao: "Encapsulated PostScript, o EPS classico",
    recursos: DOCUMENTO_SET,
  },
  FormatoImagem {
    chave: "epsi",
    rotulo: "EPSI",
    grupo: G_DOCUMENTO,
    observacao: "EPS com preview em EPS proprio",
    recursos: DOCUMENTO_SET,
  },
  FormatoImagem {
    chave: "eps2",
    rotulo: "EPS L2",
    grupo: G_DOCUMENTO,
    observacao: "EPS nivel II",
    recursos: DOCUMENTO_SET,
  },
  FormatoImagem {
    chave: "eps3",
    rotulo: "EPS L3",
    grupo: G_DOCUMENTO,
    observacao: "EPS nivel III",
    recursos: DOCUMENTO_SET,
  },
  FormatoImagem {
    chave: "ept",
    rotulo: "EPT",
    grupo: G_DOCUMENTO,
    observacao: "EPS com previa em TIFF",
    recursos: DOCUMENTO_SET,
  },
  FormatoImagem {
    chave: "ept2",
    rotulo: "EPT L2",
    grupo: G_DOCUMENTO,
    observacao: "EPS nivel II com previa em TIFF",
    recursos: DOCUMENTO_SET,
  },
  FormatoImagem {
    chave: "ept3",
    rotulo: "EPT L3",
    grupo: G_DOCUMENTO,
    observacao: "EPS nivel III com previa em TIFF",
    recursos: DOCUMENTO_SET,
  },
  FormatoImagem {
    chave: "epdf",
    rotulo: "EPDF",
    grupo: G_DOCUMENTO,
    observacao: "PDF encapsulado, para paginas isoladas",
    recursos: DOCUMENTO_SET,
  },
  FormatoImagem {
    chave: "ai",
    rotulo: "Illustrator",
    grupo: G_DOCUMENTO,
    observacao: "Adobe Illustrator, na pratica um PDF",
    recursos: DOCUMENTO_SET,
  },
  FormatoImagem {
    chave: "pocketmod",
    rotulo: "PocketMod",
    grupo: G_DOCUMENTO,
    observacao: "PDF para sorteadores de bolso",
    recursos: DOCUMENTO_SET,
  },
  FormatoImagem {
    chave: "svg",
    rotulo: "SVG",
    grupo: G_VETORIAL,
    observacao: "Vetorial; a leitura depende de Inkscape, rsvg ou interno",
    recursos: VETORIAL_SET,
  },
  FormatoImagem {
    chave: "svgz",
    rotulo: "SVGZ",
    grupo: G_VETORIAL,
    observacao: "SVG comprimido com gzip",
    recursos: VETORIAL_SET,
  },
  FormatoImagem {
    chave: "msvg",
    rotulo: "MSVG",
    grupo: G_VETORIAL,
    observacao: "SVG pelo renderizador interno do ImageMagick",
    recursos: VETORIAL_SET,
  },
  FormatoImagem {
    chave: "exr",
    rotulo: "OpenEXR",
    grupo: G_CINEMA,
    observacao: "Float linear, com varios compactadores",
    recursos: HDR_SET,
  },
  FormatoImagem {
    chave: "dpx",
    rotulo: "DPX",
    grupo: G_CINEMA,
    observacao: "SMPTE 268M, o formato das cameras de cinema",
    recursos: HDR_SET,
  },
  FormatoImagem {
    chave: "cin",
    rotulo: "Cineon",
    grupo: G_CINEMA,
    observacao: "Kodak Cineon, antes do DPX",
    recursos: HDR_SET,
  },
  FormatoImagem {
    chave: "fl32",
    rotulo: "FL32",
    grupo: G_CINEMA,
    observacao: "Float de ponto flutuante da FilmLight",
    recursos: HDR_SET,
  },
  FormatoImagem {
    chave: "hdr",
    rotulo: "Radiance",
    grupo: G_CINEMA,
    observacao: "HDR RGBE, de alto valor dinamico em texto",
    recursos: S8,
  },
  FormatoImagem {
    chave: "dds",
    rotulo: "DDS",
    grupo: G_TEXTURA,
    observacao: "DirectDraw Surface, com compressao DXT1, DXT5 ou none",
    recursos: S9,
  },
  FormatoImagem {
    chave: "dxt1",
    rotulo: "DXT1",
    grupo: G_TEXTURA,
    observacao: "DDS comprimido com DXT1, sem alpha",
    recursos: S10,
  },
  FormatoImagem {
    chave: "dxt5",
    rotulo: "DXT5",
    grupo: G_TEXTURA,
    observacao: "DDS comprimido com DXT5, com alpha",
    recursos: S11,
  },
  FormatoImagem {
    chave: "sf3",
    rotulo: "SF3",
    grupo: G_TEXTURA,
    observacao: "Simple File Format Family, feita para ser lida por codigo",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "vips",
    rotulo: "VIPS",
    grupo: G_TEXTURA,
    observacao: "Formato da biblioteca VIPS, de processamento rapido",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "mat",
    rotulo: "MATLAB",
    grupo: G_TEXTURA,
    observacao: "Nivel 5 do MATLAB, com variaveis e metadados",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "fits",
    rotulo: "FITS",
    grupo: G_CIENTIF,
    observacao: "Transporte de dados astronomicos, ponto flutuante",
    recursos: S12,
  },
  FormatoImagem {
    chave: "fts",
    rotulo: "FITS",
    grupo: G_CIENTIF,
    observacao: "Nome alternativo do FITS",
    recursos: S12,
  },
  FormatoImagem {
    chave: "pfm",
    rotulo: "PFM",
    grupo: G_CIENTIF,
    observacao: "Float portatil, usado em topografia",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "phm",
    rotulo: "PHM",
    grupo: G_CIENTIF,
    observacao: "Float de meia precisao, 16 bits",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "pam",
    rotulo: "PAM",
    grupo: G_CIENTIF,
    observacao: "Bitmap 2D com alpha e canais extras",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "pnm",
    rotulo: "PNM",
    grupo: G_CIENTIF,
    observacao: "Escolhe sozinho entre PBM, PGM e PPM",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "pgm",
    rotulo: "PGM",
    grupo: G_CIENTIF,
    observacao: "Mapa de tons de cinza portatil",
    recursos: S12,
  },
  FormatoImagem {
    chave: "ppm",
    rotulo: "PPM",
    grupo: G_CIENTIF,
    observacao: "Mapa de cores portatil, RGB simples",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "pbm",
    rotulo: "PBM",
    grupo: G_CIENTIF,
    observacao: "Bitmap preto e branco, 1 bit por pixel",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "fax",
    rotulo: "FAX",
    grupo: G_FAX,
    observacao: "Group 3; a largura e fixa em 1728 pontos",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "g3",
    rotulo: "G3",
    grupo: G_FAX,
    observacao: "Fax Group 3",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "g4",
    rotulo: "G4",
    grupo: G_FAX,
    observacao: "Fax Group 4, sem compressao de linha morta",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "group4",
    rotulo: "CCITT G4",
    grupo: G_FAX,
    observacao: "CCITT G4 dentro de TIFF, so preto e branco",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "rgb",
    rotulo: "RGB bruto",
    grupo: G_BRUTO,
    observacao: "Pixels crus, sem cabecalho; precisa de -size na leitura",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "rgba",
    rotulo: "RGBA bruto",
    grupo: G_BRUTO,
    observacao: "Pixels crus RGB com alpha",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "rgbo",
    rotulo: "RGBO bruto",
    grupo: G_BRUTO,
    observacao: "Pixels crus RGB com opacidade",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "bgr",
    rotulo: "BGR bruto",
    grupo: G_BRUTO,
    observacao: "Pixels crus na ordem azul, verde, vermelho",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "bgra",
    rotulo: "BGRA bruto",
    grupo: G_BRUTO,
    observacao: "Pixels crus BGR com alpha",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "bgro",
    rotulo: "BGRO bruto",
    grupo: G_BRUTO,
    observacao: "Pixels crus BGR com opacidade",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "cmyk",
    rotulo: "CMYK bruto",
    grupo: G_BRUTO,
    observacao: "Tinta quase pronta para impressao",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "cmyka",
    rotulo: "CMYKA bruto",
    grupo: G_BRUTO,
    observacao: "CMYK com alpha",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "gray",
    rotulo: "GRAY bruto",
    grupo: G_BRUTO,
    observacao: "Um canal por pixel, sem cor",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "graya",
    rotulo: "GRAYA bruto",
    grupo: G_BRUTO,
    observacao: "Cinza com alpha",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "ycbcr",
    rotulo: "YCbCr bruto",
    grupo: G_BRUTO,
    observacao: "Espaco de video, usado em transmissao",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "ycbcra",
    rotulo: "YCbCrA bruto",
    grupo: G_BRUTO,
    observacao: "Espaco de video com alpha",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "yuv",
    rotulo: "YUV bruto",
    grupo: G_BRUTO,
    observacao: "CCIR 601, com subamostragem 4:2:2",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "uyvy",
    rotulo: "UYVY bruto",
    grupo: G_BRUTO,
    observacao: "YUV intercalado de 16 bits por pixel",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "pal",
    rotulo: "PAL",
    grupo: G_BRUTO,
    observacao: "UYVY de 16 bits, para video",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "mono",
    rotulo: "MONO",
    grupo: G_BRUTO,
    observacao: "Um bit por pixel, o menor formato que existe",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "map",
    rotulo: "MAP",
    grupo: G_BRUTO,
    observacao: "Indices de cor e tabela de paleta",
    recursos: BRUTO_SET,
  },
  FormatoImagem {
    chave: "txt",
    rotulo: "TXT",
    grupo: G_TEXTO,
    observacao: "Cada pixel vira um numero em texto",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "ftxt",
    rotulo: "FTXT",
    grupo: G_TEXTO,
    observacao: "Multispectral em texto formatado, com nome dos canais",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "brf",
    rotulo: "BRF",
    grupo: G_TEXTO,
    observacao: "Braille ASCII de 6 pontos",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "isobrl",
    rotulo: "ISOBRL",
    grupo: G_TEXTO,
    observacao: "Braille ISO/TR 11548 de 8 pontos",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "isobrl6",
    rotulo: "ISOBRL6",
    grupo: G_TEXTO,
    observacao: "Braille ISO/TR 11548 de 6 pontos",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "ubrl",
    rotulo: "UBRL",
    grupo: G_TEXTO,
    observacao: "Braille em Unicode, 8 pontos",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "ubrl6",
    rotulo: "UBRL6",
    grupo: G_TEXTO,
    observacao: "Braille em Unicode, 6 pontos",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "art",
    rotulo: "ART",
    grupo: G_LEGADO,
    observacao: "Clip art do Mac e do 1st Publisher",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "avs",
    rotulo: "AVS",
    grupo: G_LEGADO,
    observacao: "Formato de imagem do AVS",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "sixel",
    rotulo: "SIXEL",
    grupo: G_LEGADO,
    observacao: "SIXEL dos terminais DEC, dos anos 80",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "six",
    rotulo: "SIX",
    grupo: G_LEGADO,
    observacao: "Nome curto do SIXEL",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "xbm",
    rotulo: "XBM",
    grupo: G_LEGADO,
    observacao: "Bitmap do X Window, so preto e branco e em texto C",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "xpm",
    rotulo: "XPM",
    grupo: G_LEGADO,
    observacao: "Pixmap do X Window, em texto, com alpha opcional",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "picon",
    rotulo: "PICON",
    grupo: G_LEGADO,
    observacao: "Icone pessoal, do NeXT ao Mac",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "pcd",
    rotulo: "Photo CD",
    grupo: G_LEGADO,
    observacao: "Photo CD; a escrita para no tamanho 768x512",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "pcds",
    rotulo: "Photo CD sRGB",
    grupo: G_LEGADO,
    observacao: "Photo CD com as tabelas de cor do sRGB",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "wpg",
    rotulo: "WPG",
    grupo: G_LEGADO,
    observacao: "WordPerfect Graphics, muito antigo",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "pict",
    rotulo: "PICT",
    grupo: G_LEGADO,
    observacao: "QuickDraw do Macintosh, com alpha",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "pct",
    rotulo: "PCT",
    grupo: G_LEGADO,
    observacao: "PICT do Macintosh, em arquivo separado",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "cal",
    rotulo: "CAL",
    grupo: G_LEGADO,
    observacao: "CALS tipo 1, para plantas tecnicas",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "cals",
    rotulo: "CALS",
    grupo: G_LEGADO,
    observacao: "CALS tipo 1, com o nome completo do padrao",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "otb",
    rotulo: "OTB",
    grupo: G_LEGADO,
    observacao: "On-the-air bitmap, da transmissao de TV",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "rgf",
    rotulo: "RGF",
    grupo: G_LEGADO,
    observacao: "LEGO Mindstorms EV3, so preto e branco",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "aai",
    rotulo: "AAI",
    grupo: G_LEGADO,
    observacao: "AAI Dune, formato CAD antigo",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "palm",
    rotulo: "Palm",
    grupo: G_LEGADO,
    observacao: "Pixmap do Palm OS, dos primeiros pocket PC",
    recursos: REDIM_ALFA,
  },
  FormatoImagem {
    chave: "pdb",
    rotulo: "PDB",
    grupo: G_LEGADO,
    observacao: "Banco de imagens do Palm OS",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "vicar",
    rotulo: "VICAR",
    grupo: G_LEGADO,
    observacao: "Raster da NASA, usado em missao espacial",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "hrz",
    rotulo: "HRZ",
    grupo: G_LEGADO,
    observacao: "Slow Scan TV, 256 por 240 em tons de cinza",
    recursos: SO_REDIM,
  },
  FormatoImagem {
    chave: "wbmp",
    rotulo: "WBMP",
    grupo: G_LEGADO,
    observacao: "Bitmap sem fio dos telefones antigos",
    recursos: SO_REDIM,
  },
];

pub const EXR_COMPRESSAO: [&str; 10] = [
  "NONE", "NONE", "RLE", "RLE", "RLE", "ZIPS", "ZIP", "ZIP", "PIZ", "PIZ",
];

pub const ENTRADAS: [&str; 19] = [
  "jfif", "jif", "jpz", "jpx", "jpf", "tpic", "cin", "rs", "sgi", "sfw", "xwd", "dcm", "dic",
  "otb", "psb", "ras", "vicar", "emf", "wmf",
];

pub const ENTRADAS_EXTRA: [&str; 13] = [
  "cr2", "cr3", "crw", "nef", "arw", "dng", "orf", "rw2", "srw", "raf", "pef", "raw", "jpt",
];

pub fn normalizar_chave(s: &str) -> String {
  let s = s.trim().to_ascii_lowercase();
  let nome = s.rsplit(['/', '\\']).next().unwrap_or(&s);
  let ext = nome.split_once('.').map(|(_, e)| e).unwrap_or(nome);
  ext.to_string()
}

pub fn info(chave: &str) -> FormatoImagem {
  let k = normalizar_chave(chave);
  CATALOGO
    .iter()
    .find(|f| f.chave == k)
    .copied()
    .unwrap_or(CATALOGO[0])
}

pub fn existe(chave: &str) -> bool {
  let k = normalizar_chave(chave);
  CATALOGO.iter().any(|f| f.chave == k)
}

pub fn suporta(chave: &str, recurso: u16) -> bool {
  info(chave).recursos & recurso != 0
}

pub fn grupo_de(chave: &str) -> &'static str {
  info(chave).grupo
}

pub fn cabecalho_de_grupo(grupo: &str) -> String {
  format!("--- {grupo} ---")
}

pub fn entrada_suportada(chave: &str) -> bool {
  let g = info(chave).grupo;
  !g.eq_ignore_ascii_case(G_TEXTO) && !g.eq_ignore_ascii_case(G_BRUTO)
}

pub fn eh_entrada_de_imagem(arquivo: &str, disponiveis: Option<&HashMap<String, bool>>) -> bool {
  let Some((_, ext)) = arquivo.rsplit_once('.') else {
    return false;
  };
  let k = ext.to_ascii_lowercase();
  if existe(&k) && entrada_suportada(&k) {
    return true;
  }
  if ENTRADAS.contains(&k.as_str()) || ENTRADAS_EXTRA.contains(&k.as_str()) {
    return true;
  }
  disponiveis.is_some_and(|m| m.get(&k).copied().unwrap_or(false))
}

pub fn prefixo_de(chave: &str) -> String {
  format!("{}:", normalizar_chave(chave))
}

pub fn extensao_de(chave: &str) -> String {
  normalizar_chave(chave)
}

/// Interpreta a saída de `magick -list format`: modo de 3 caracteres, 2º = `w`/`W`.
pub fn parse_disponibilidade(saida: &str) -> HashMap<String, bool> {
  let mut mapa = HashMap::new();
  for linha in saida.lines().skip(1) {
    let mut campos = linha.split_whitespace();
    let Some(chave) = campos.next() else { continue };
    let Some(modo) = campos.next() else { continue };
    let chars: Vec<char> = modo.chars().collect();
    if chars.len() == 3
      && matches!(chars[0], 'r' | 'R' | '-')
      && matches!(chars[1], 'w' | 'W' | '-')
      && matches!(chars[2], '+' | '-')
    {
      mapa.insert(chave.to_ascii_lowercase(), matches!(chars[1], 'w' | 'W'));
    }
  }
  mapa
}

#[derive(Debug, Clone)]
pub struct OpcoesConversao {
  pub qualidade: i32,
  pub compressao: i32,
  pub redimensionar: bool,
  pub largura: i32,
  pub altura: i32,
  pub manter_proporcao: bool,
  pub aplicar_alpha: bool,
  pub cor_fundo: String,
  pub reduzir_cores: i32,
  pub remover_metadados: bool,
  pub progressivo: bool,
  pub sem_perda: bool,
}

impl Default for OpcoesConversao {
  fn default() -> Self {
    Self {
      qualidade: -1,
      compressao: -1,
      redimensionar: false,
      largura: 0,
      altura: 0,
      manter_proporcao: true,
      aplicar_alpha: true,
      cor_fundo: "#FFFFFF".into(),
      reduzir_cores: 0,
      remover_metadados: false,
      progressivo: false,
      sem_perda: false,
    }
  }
}

/// Constrói os argumentos de conversão, fiel a `ArgumentosConversao` (`uimageformats.pas`).
pub fn argumentos_conversao(chave: &str, op: &OpcoesConversao) -> Vec<String> {
  let fmt = info(chave);
  let k = fmt.chave;
  let mut args = vec!["-write".into(), "null:".into()];

  if op.sem_perda {
    match k {
      "png" | "png00" | "png32" | "png24" | "png8" | "png48" | "png64" | "apng" | "mng" | "jng" => {
        args.push("-define".into());
        args.push("png:compression-level=9".into());
      }
      "webp" => {
        args.push("-define".into());
        args.push("webp:lossless=true".into());
      }
      "jxl" => {
        args.push("-define".into());
        args.push("jxl:lossless=true".into());
      }
      "avif" | "heic" => {
        args.push("-define".into());
        args.push("heic:speed=0".into());
      }
      _ => {}
    }
  } else if op.qualidade >= 0 && (fmt.recursos & R_QUALIDADE != 0) {
    args.push("-quality".into());
    args.push(op.qualidade.to_string());
  }

  if op.compressao >= 0 {
    match k {
      "png" | "png00" | "png32" | "png24" | "png8" | "png48" | "png64" | "apng" => {
        args.push("-define".into());
        args.push(format!("png:compression-level={}", op.compressao.min(9)));
        args.push("-define".into());
        args.push("png:compression-filter=5".into());
      }
      "tiff" | "tiff64" | "ptif" => {
        args.push("-compress".into());
        args.push(
          if op.compressao >= 6 {
            "Zip"
          } else if op.compressao >= 3 {
            "LZW"
          } else {
            "None"
          }
          .into(),
        );
      }
      "psd" | "psb" => {
        args.push("-compress".into());
        args.push(if op.compressao >= 5 { "Zip" } else { "RLE" }.into());
      }
      "exr" => {
        args.push("-define".into());
        args.push(format!(
          "exr:compression-type={}",
          EXR_COMPRESSAO[op.compressao.clamp(0, 9) as usize]
        ));
      }
      "svg" => {
        args.push("-define".into());
        args.push("svg:parse-huge=true".into());
      }
      "dds" | "dxt1" | "dxt5" => {
        let v = match op.compressao {
          0..=2 => "dxt1",
          3..=6 => "dxt5",
          7..=8 => "none",
          _ => "dxt5",
        };
        args.push("-define".into());
        args.push(format!("dds:compression={v}"));
      }
      _ => {}
    }
  }

  if op.reduzir_cores > 0 {
    args.push("-colors".into());
    args.push(op.reduzir_cores.to_string());
  }
  if matches!(k, "gif" | "gif87") {
    args.push("-layers".into());
    args.push("Optimize".into());
  }
  if op.progressivo {
    args.push("-interlace".into());
    args.push("Plane".into());
  }
  if matches!(k, "jpeg" | "jpg" | "jpe" | "pjpe" | "pjpeg" | "jps") {
    args.push("-sampling-factor".into());
    args.push("4:2:0".into());
  }
  if matches!(k, "ico" | "cur" | "icon") {
    args.push("-define".into());
    args.push("icon:auto-resize=256,128,64,48,32,16".into());
  }
  if op.compressao == 0 && matches!(k, "pnm" | "pgm" | "ppm" | "pbm" | "pam") {
    args.push("-compress".into());
    args.push("none".into());
  }
  if !op.aplicar_alpha && (fmt.recursos & (R_ALPHA | R_TRANSPARENCIA) != 0) {
    args.push("-background".into());
    args.push(op.cor_fundo.clone());
    args.push("-alpha".into());
    args.push("remove".into());
    args.push("-alpha".into());
    args.push("off".into());
  }
  if op.redimensionar && (op.largura > 0 || op.altura > 0) {
    let w = if op.largura > 0 {
      op.largura.to_string()
    } else {
      "".into()
    };
    let h = if op.altura > 0 {
      op.altura.to_string()
    } else {
      "".into()
    };
    let sufixo = if op.manter_proporcao { '>' } else { '!' };
    args.push("-resize".into());
    args.push(format!("{w}x{h}{sufixo}"));
  }
  if op.remover_metadados {
    args.push("-strip".into());
  }
  if matches!(k, "exr" | "fl32" | "pfm" | "phm" | "fits" | "fts") {
    args.push("-define".into());
    args.push("quantum:format=floating-point".into());
  }
  args
}

pub fn eh_arquivo_de_imagem(path: &Path, disponiveis: Option<&HashMap<String, bool>>) -> bool {
  path
    .file_name()
    .and_then(|n| n.to_str())
    .is_some_and(|n| eh_entrada_de_imagem(n, disponiveis))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn catalogo_tem_142_formatos() {
    assert_eq!(CATALOGO.len(), 142);
    assert_eq!(info(".PNG").chave, "png");
    assert_eq!(info("desconhecido").chave, "png");
  }

  #[test]
  fn argumentos_de_conversao_jpeg_e_png() {
    let op = OpcoesConversao {
      qualidade: 90,
      redimensionar: true,
      largura: 1280,
      altura: 720,
      ..Default::default()
    };
    let jpg = argumentos_conversao("jpg", &op);
    assert!(jpg.contains(&"-quality".to_string()));
    assert!(jpg.contains(&"1280x720>".to_string()));
    assert!(jpg.contains(&"4:2:0".to_string()));
  }

  #[test]
  fn interpreta_disponibilidade() {
    let saida = "Format  Mode  Description\nPNG     rw-   Portable Network Graphics\nABC     r--   Read only\n";
    let m = parse_disponibilidade(saida);
    assert_eq!(m.get("png"), Some(&true));
    assert_eq!(m.get("abc"), Some(&false));
  }
}
