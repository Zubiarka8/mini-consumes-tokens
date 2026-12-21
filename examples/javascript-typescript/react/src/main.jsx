import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
// Bootstrap first so the app stylesheet imported by App can override it.
import "bootstrap/dist/css/bootstrap.min.css";
import App from "./App";
createRoot(document.getElementById("root")).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
