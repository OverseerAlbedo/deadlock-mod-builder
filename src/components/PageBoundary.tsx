// i18n-area: shell
import { Component, type ReactNode } from 'react';
import { useT } from '../i18n';

function PageStopped({ unsaved, again }: { unsaved: boolean; again: () => void }) {
  const t = useT();
  return <div className="capability-notice" role="alert"><strong>{t('This page stopped because of an error.')}</strong>
    <p>{unsaved ? t('Your project is still open. Save it now, then try the page again.') : t('Your project is still open and has no unsaved changes.')} {t('Details in Notifications.')}</p>
    <button onClick={again}>{t('Try the page again')}</button></div>;
}

/** Makes its content while it is drawn itself, so that an error in making it is held by the boundary around it. */
export const Drawn = ({ draw }: { draw: () => ReactNode }) => <>{draw()}</>;
/** What stands in the place of a bar that stopped, beside what the bar cannot do without. */
export function BarStopped({ text, again }: { text: string; again: () => void }) {
  const t = useT();
  return <div className="bar-stopped" role="alert"><strong>{text}</strong> <span>{t('Details in Logs.')}</span> <button className="tertiary" onClick={again}>{t('Try again')}</button></div>;
}

interface Props { page: string; /** The page is the open one. */ shown: boolean; /** The open project: another one gets the page anew. */ project?: string; unsaved: boolean; stopped: (page: string, error: unknown, where: string) => void; /** Drawn in place of what stopped, instead of the page's message. */ instead?: (again: () => void) => ReactNode; children: ReactNode }
/** Keeps an error of one page to that page: the sidebar, the top bar and the other pages go on, and so does the open project. The two bars have one each.
 * It stays in place while its page comes and goes, as an error in a page's clean-up reaches only what is still there. The page is made
 * anew by its button, when it is opened again, and for another project. */
export class PageBoundary extends Component<Props, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() { return { failed: true }; }
  componentDidCatch(error: unknown, info: { componentStack?: string | null }) { this.props.stopped(this.props.page, error, info.componentStack ?? ''); }
  // `before.failed`: not for an error of this very opening, which would go round and round.
  componentDidUpdate(props: Props, before: { failed: boolean }) {
    if (before.failed && this.state.failed && ((this.props.shown && !props.shown) || this.props.project !== props.project)) this.setState({ failed: false });
  }
  render() {
    if (!this.state.failed) return this.props.children;
    if (this.props.instead) return this.props.instead(() => this.setState({ failed: false }));
    return this.props.shown ? <PageStopped unsaved={this.props.unsaved} again={() => this.setState({ failed: false })}/> : null;
  }
}
