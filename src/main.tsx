import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { PermissionGuide } from "./components/PermissionGuide";
import "./index.css";
ReactDOM.createRoot(document.getElementById("root")!).render(<React.StrictMode>{new URLSearchParams(window.location.search).get("view") === "guide" ? <PermissionGuide /> : <App />}</React.StrictMode>);
