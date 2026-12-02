import { Component } from 'react';
import type { ReactNode } from 'react';

export class DashboardErrorBoundary extends Component<{ children: ReactNode }, { failed: boolean }> {
  state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  render() {
    if (!this.state.failed) return this.props.children;
    return <main className="startup-status" role="alert">
      <h1>Dashboard could not load</h1>
      <p>Reload this window. If it still fails, restart the app from the project terminal.</p>
      <button type="button" onClick={() => window.location.reload()}>Reload dashboard</button>
    </main>;
  }
}
