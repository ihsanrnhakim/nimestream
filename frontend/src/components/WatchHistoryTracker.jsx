import { useEffect } from 'react';

export default function WatchHistoryTracker({
  animeTitle,
  episodeTitle,
  slug,
  thumb,
  source = 'Otakudesu',
}) {
  useEffect(() => {
    if (!animeTitle || !slug) return;
    try {
      const historyStr = localStorage.getItem('ns_watch_history');
      let history = historyStr ? JSON.parse(historyStr) : [];
      if (!Array.isArray(history)) history = [];

      history = history.filter((item) => {
        const cleanItemTitle = (item.animeTitle || '').toLowerCase().replace(/[^a-z0-9]/g, '');
        const cleanTargetTitle = animeTitle.toLowerCase().replace(/[^a-z0-9]/g, '');
        return item.slug !== slug && cleanItemTitle !== cleanTargetTitle;
      });

      history.unshift({
        animeTitle,
        episodeTitle,
        slug,
        thumb,
        source,
        watchedAt: new Date().toISOString(),
      });

      localStorage.setItem('ns_watch_history', JSON.stringify(history.slice(0, 24)));
    } catch (e) {
      console.error('Failed to save watch history:', e);
    }
  }, [animeTitle, episodeTitle, slug, thumb, source]);

  return null;
}
