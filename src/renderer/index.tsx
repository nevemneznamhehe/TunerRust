import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './App';
import { installDesktopBridge } from './lib/desktopBridge';
import './styles/globals.css';

installDesktopBridge();

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);
