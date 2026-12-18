import { Component } from "react";

/* If WebGL is blocked or the stage fails, the hero drops to its poster
 * instead of leaving a hole. */
export default class ErrorBoundary extends Component {
  constructor(props) {
    super(props);
    this.state = { failed: false };
  }

  static getDerivedStateFromError() {
    return { failed: true };
  }

  componentDidCatch(error) {
    console.warn("[asraab] 3D stage fell back to static art:", error && error.message ? error.message : error);
    if (this.props.onError) this.props.onError(error);
  }

  render() {
    return this.state.failed ? this.props.fallback : this.props.children;
  }
}
