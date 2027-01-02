const PALETTES = {
  fieldnotes: {
    dark: {
      bg: "#111417", panel: "#171a1e", line: "#292e33", muted: "#a7afb3", text: "#e7e9eb",
      teal: "#81c8bc", amber: "#e7a75f", accentContrast: "#14201e", accentSoft: "#222a28", accentText: "#a8d3c7",
      rail: "#101215", surface: "#1d2226", surfaceHover: "#252b2e",
      controlBg: "#141719", controlText: "#e7e9eb", controlBorder: "#394143", cardBg: "#191d20",
      cardBorder: "#303639", heroBg: "linear-gradient(130deg,#202b2b,#1c2325 72%)",
    },
    light: {
      bg: "#f3f5f2", panel: "#e8ede9", line: "#d2dbd5", muted: "#56645d", text: "#27332f",
      teal: "#287766", amber: "#a6672d", accentContrast: "#ffffff", accentSoft: "#dce9e1", accentText: "#286b5b",
      rail: "#e4eae6", surface: "#f7f8f6", surfaceHover: "#dce6df",
      controlBg: "#ffffff", controlText: "#27332f", controlBorder: "#bdc9c1", cardBg: "#e8ede9",
      cardBorder: "#d0d9d3", heroBg: "linear-gradient(130deg,#dce8e2,#d7e0df 72%)",
    },
  },
  forest: {
    dark: {
      bg: "#0d1610", panel: "#142019", line: "#304136", muted: "#a7b9aa", text: "#e3efe5",
      teal: "#8ed3a0", amber: "#ddb16f", accentContrast: "#0a130d", accentSoft: "#203227", accentText: "#a9ddb6",
      rail: "#0a130d", surface: "#17251b", surfaceHover: "#24382a",
      controlBg: "#142019", controlText: "#e3efe5", controlBorder: "#49614d", cardBg: "#17251b",
      cardBorder: "#30483a", heroBg: "linear-gradient(130deg,#183322,#14241b 72%)",
    },
    light: {
      bg: "#f1f5ef", panel: "#e2ece2", line: "#c8d8c8", muted: "#4b6150", text: "#223629",
      teal: "#246b3b", amber: "#865b27", accentContrast: "#ffffff", accentSoft: "#d9eadb", accentText: "#286b3d",
      rail: "#dce9dc", surface: "#f8fbf7", surfaceHover: "#d5e4d4",
      controlBg: "#ffffff", controlText: "#223629", controlBorder: "#a9bdaa", cardBg: "#e2ece2",
      cardBorder: "#c5d6c7", heroBg: "linear-gradient(130deg,#dcebdc,#d4e5d6 72%)",
    },
  },
  signal: {
    dark: {
      bg: "#101820", panel: "#17232d", line: "#344854", muted: "#aabac4", text: "#e3edf2",
      teal: "#67c6dd", amber: "#ff9b68", accentContrast: "#0c141b", accentSoft: "#1b303b", accentText: "#86d8e9",
      rail: "#0c141b", surface: "#1a2934", surfaceHover: "#283d4a",
      controlBg: "#15222b", controlText: "#e3edf2", controlBorder: "#476171", cardBg: "#192731",
      cardBorder: "#344b59", heroBg: "linear-gradient(130deg,#1a3540,#17232d 72%)",
    },
    light: {
      bg: "#f1f5f8", panel: "#e3edf2", line: "#c9d9e2", muted: "#506472", text: "#243944",
      teal: "#116d84", amber: "#ad5228", accentContrast: "#ffffff", accentSoft: "#dbeef4", accentText: "#176c81",
      rail: "#e0eaf0", surface: "#f8fbfd", surfaceHover: "#d7e6ee",
      controlBg: "#ffffff", controlText: "#243944", controlBorder: "#adc2cd", cardBg: "#e3edf2",
      cardBorder: "#c7d8e1", heroBg: "linear-gradient(130deg,#d9eaf0,#d1e1eb 72%)",
    },
  },
  violet: {
    dark: {
      bg: "#17131e", panel: "#201b2a", line: "#3e354e", muted: "#b9afc7", text: "#eee8f6",
      teal: "#bba8f0", amber: "#e6a85f", accentContrast: "#17131e", accentSoft: "#332a42", accentText: "#cbbaf5",
      rail: "#130f19", surface: "#282234", surfaceHover: "#382f49",
      controlBg: "#201b2a", controlText: "#eee8f6", controlBorder: "#594d69", cardBg: "#241f30",
      cardBorder: "#40374f", heroBg: "linear-gradient(130deg,#342a43,#221d2d 72%)",
    },
    light: {
      bg: "#f5f2f8", panel: "#ebe5f1", line: "#d8cfe0", muted: "#62576d", text: "#35283e",
      teal: "#6345a5", amber: "#965c12", accentContrast: "#ffffff", accentSoft: "#e9e0f3", accentText: "#6345a5",
      rail: "#e9e2ee", surface: "#fbf9fc", surfaceHover: "#e3d9ed",
      controlBg: "#ffffff", controlText: "#35283e", controlBorder: "#c2b5d0", cardBg: "#ebe5f1",
      cardBorder: "#d5cbdf", heroBg: "linear-gradient(130deg,#e8dff0,#ded9ed 72%)",
    },
  },
};

export function getPaletteTokens(palette, theme) {
  return PALETTES[palette]?.[theme] ?? PALETTES.fieldnotes[theme === "light" ? "light" : "dark"];
}

export function applyAppearancePalette(root, palette, theme) {
  const tokens = getPaletteTokens(palette, theme);
  for (const [name, value] of Object.entries(tokens)) {
    const property = name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
    root.style.setProperty(`--${property}`, value);
  }
}
