import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { WarningList } from "../src/WarningList";
import "./style.css";

// The rest of the page is static HTML. Law pages have no script.
const root = document.getElementById("warnings");
if (root === null) {
  throw new Error("#warnings is missing");
}
createRoot(root).render(
  <StrictMode>
    <WarningList />
  </StrictMode>,
);
