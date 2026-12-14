import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./index.css";
import { MainWindow } from "./windows/MainWindow";
import { CropOverlayWindow } from "./windows/CropOverlayWindow";
import { HudOverlayWindow } from "./windows/HudOverlayWindow";

const params = new URLSearchParams(window.location.search);
const win = params.get("window") ?? "main";

function RootRouter() {
  if (win === "crop") return <CropOverlayWindow />;
  if (win === "hud") return <HudOverlayWindow />;
  return <MainWindow />;
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <RootRouter />
  </StrictMode>,
);
