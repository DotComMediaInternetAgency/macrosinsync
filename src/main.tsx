import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { TrayPanel } from "./components/TrayPanel";
import { applyStoredTheme } from "./themes";
import "./index.css";
applyStoredTheme();
ReactDOM.createRoot(document.getElementById("root")!).render(<React.StrictMode>{new URLSearchParams(window.location.search).get("view") === "panel" ? <TrayPanel /> : <App />}</React.StrictMode>);
