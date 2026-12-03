import { BrowserRouter, Routes, Route } from 'react-router-dom';
import Header from './components/Header';
import PageProgressBar from './components/PageProgressBar';
import HomePage from './pages/HomePage';
import { OngoingPage, CompletePage, BatchListPage, GenreDetailPage } from './pages/ListPages';
import AnimeListPage from './pages/AnimeListPage';
import GenreListPage from './pages/GenreListPage';
import JadwalPage from './pages/JadwalPage';
import SearchPage from './pages/SearchPage';
import RiwayatPage from './pages/RiwayatPage';
import AnimeDetailPage from './pages/AnimeDetailPage';
import EpisodePage from './pages/EpisodePage';
import { BatchDetailPage, KusoBatchDetailPage } from './pages/BatchDetailPage';

export default function App() {
  return (
    <BrowserRouter>
      <PageProgressBar />
      <Header />
      <Routes>
        <Route path="/" element={<HomePage />} />
        <Route path="/ongoing-anime" element={<OngoingPage />} />
        <Route path="/complete-anime" element={<CompletePage />} />
        <Route path="/batch-list" element={<BatchListPage />} />
        <Route path="/anime-list" element={<AnimeListPage />} />
        <Route path="/genre-list" element={<GenreListPage />} />
        <Route path="/genres/:slug" element={<GenreDetailPage />} />
        <Route path="/jadwal-rilis" element={<JadwalPage />} />
        <Route path="/search" element={<SearchPage />} />
        <Route path="/riwayat" element={<RiwayatPage />} />
        <Route path="/anime/:slug" element={<AnimeDetailPage />} />
        <Route path="/episode/:slug" element={<EpisodePage />} />
        <Route path="/batch/:slug" element={<BatchDetailPage />} />
        <Route path="/batch/kuso/:slug" element={<KusoBatchDetailPage />} />
        <Route path="*" element={<HomePage />} />
      </Routes>
      <footer>
        <div className="support-section">
          <p className="support-title">☕ Dukung Developer</p>
          <div className="support-buttons">
            <a
              href="https://trakteer.id/ryuzure"
              target="_blank"
              rel="noopener noreferrer"
              className="btn-support btn-bmc"
            >
              Trakteer
            </a>
            <a
              href="https://saweria.co/irnhakim"
              target="_blank"
              rel="noopener noreferrer"
              className="btn-support btn-saweria"
            >
              Saweria
            </a>
          </div>
        </div>
        <p>
          NimeStream &copy; 2026. Made with <span>&hearts;</span> for Anime Lovers.
        </p>
        <p style={{ fontSize: '0.75rem', marginTop: '0.25rem', opacity: 0.7 }}>
          All data scraped from Internet. We do not store any files on our server.
        </p>
      </footer>
    </BrowserRouter>
  );
}
