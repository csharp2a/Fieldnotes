export function mermaidConfig(theme) {
  return {
    startOnLoad: false,
    theme: theme === "dark" ? "dark" : "default",
    securityLevel: "strict",
    output: { cssVariables: false },
  };
}