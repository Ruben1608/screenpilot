// The HTML of every page. Each page is clean except for its one planted bug.

export interface PageContext {
  /** Whether the planted bugs are switched on. */
  bugs: boolean;
  /** The second origin, which stands in for someone else's website. */
  otherUrl: string;
}

/** Wraps a page body in a complete, valid document. */
export function layout(title: string, body: string): string {
  return `<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <link rel="icon" href="data:,">
    <title>${title} - Fixture LMS</title>
    <style>
      body { font: 1rem/1.5 system-ui, sans-serif; max-width: 40rem; margin: 2rem auto; padding: 0 1rem; color: #1a1a1a; background: #fff; }
      a { color: #0b4fa8; }
    </style>
  </head>
  <body>
    <nav aria-label="Main"><a href="/">All courses</a></nav>
    <main>
      <h1>${title}</h1>
      ${body}
    </main>
  </body>
</html>
`;
}

/** The control page: it has no planted bug. */
export function courseList(): string {
  return layout(
    "Courses",
    `<ul>
        <li><a href="/quiz">Quiz</a></li>
        <li><a href="/lessons/1">Lesson 1</a></li>
        <li><a href="/lessons/2">Lesson 2</a></li>
        <li><a href="/lessons/3">Lesson 3</a></li>
        <li><a href="/lessons/4">Lesson 4</a></li>
        <li><a href="/lessons/5">Lesson 5</a></li>
        <li><a href="/grades">Grades</a></li>
        <li><a href="/login">Log in</a></li>
      </ul>`,
  );
}
