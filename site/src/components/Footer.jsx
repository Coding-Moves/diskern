import { Link } from 'react-router-dom'

export default function Footer() {
  return (
    <footer className="footer">
      <p>
        Diskern is open source under the MIT License.{' '}
        <a
          href="https://github.com/Coding-Moves/diskern"
          target="_blank"
          rel="noopener noreferrer"
        >
          View the code on GitHub
        </a>
        .{' '}
        <Link to="/support">Support the project</Link>.
      </p>
    </footer>
  )
}
