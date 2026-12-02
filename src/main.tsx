import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App';
import { DashboardErrorBoundary } from './components/DashboardErrorBoundary';
import './styles.css';

const root = document.getElementById('root');
if (!root) throw new Error('Missing application root');

createRoot(root).render(
  <StrictMode>
    <DashboardErrorBoundary><App /></DashboardErrorBoundary>
  </StrictMode>,
);
