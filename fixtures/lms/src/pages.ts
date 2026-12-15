// The HTML of every page. Each page is clean except for its one planted bug.
import { QUESTIONS } from "./quiz.ts";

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

/** The quiz. `result` is the score to show, or null before the quiz is submitted. */
export function quizPage(result: number | null): string {
  const questions = QUESTIONS.map(
    ({ name, text, options }) => `<fieldset>
          <legend>${text}</legend>
          ${options
            .map((value) => `<label><input type="radio" name="${name}" value="${value}"> ${value}</label>`)
            .join("\n          ")}
        </fieldset>`,
  ).join("\n        ");
  const status = result === null ? "" : `<p role="status">${result} / ${QUESTIONS.length}</p>`;
  return layout(
    "Quiz",
    `${status}
      <form method="post" action="/quiz">
        ${questions}
        <button type="submit">Submit</button>
      </form>`,
  );
}

/** The login form. `error` is the message to show, if any. */
export function loginPage(error: string | null): string {
  return layout(
    "Log in",
    `${error === null ? "" : `<p role="alert">${error}</p>`}
      <p>Demo account: <strong>student</strong>, password <strong>student-demo</strong>. It protects nothing.</p>
      <form method="post" action="/login">
        <p><label>Username <input name="username" autocomplete="username"></label></p>
        <p><label>Password <input name="password" type="password" autocomplete="current-password"></label></p>
        <button type="submit">Log in</button>
      </form>`,
  );
}

export type LessonNumber = 1 | 2 | 3 | 4 | 5;

/** One lesson. Each has exactly one planted bug, listed in planted-bugs.json. */
export function lessonPage(number: LessonNumber, context: PageContext): string {
  return layout(`Lesson ${number}`, lessonBody(number, context));
}

function lessonBody(number: LessonNumber, { bugs, otherUrl }: PageContext): string {
  switch (number) {
    case 1:
      // Planted bug: no alt text and no label.
      return bugs
        ? `<img src="/assets/diagram.svg">
      <p>Write down what the diagram shows.</p>
      <input type="text" name="note">`
        : `<img src="/assets/diagram.svg" alt="The water cycle">
      <p>Write down what the diagram shows.</p>
      <label>Your note <input type="text" name="note"></label>`;
    case 2:
      // Planted bug: an uncaught error.
      return `<p>This lesson keeps track of your progress.</p>${
        bugs ? `\n      <script>throw new Error("Lesson 2 failed to start");</script>` : ""
      }`;
    case 3:
      // Planted bug: an error that only shows in the console.
      return `<p>This lesson saves your progress as you read.</p>${
        bugs ? `\n      <script>console.error("Lesson 3: progress was not saved");</script>` : ""
      }`;
    case 4:
      // Planted bug: the file does not exist.
      return `<p>Study the handout.</p>
      <img src="/assets/${bugs ? "missing-handout" : "handout"}.svg" alt="Handout">`;
    case 5:
      // Planted bug: the script comes from someone else's website.
      return `<p>This lesson uses a small widget.</p>
      <script src="${bugs ? otherUrl : "/assets"}/widget.js"></script>`;
  }
}

/** Grades, loaded from an API. The planted bug is in the API, not on this page. */
export function gradesPage(): string {
  return layout(
    "Grades",
    `<p role="status">Loading grades...</p>
      <script>
        fetch("/api/grades").then(async (response) => {
          const status = document.querySelector("[role=status]");
          if (!response.ok) {
            status.textContent = "Grades could not be loaded.";
            return;
          }
          const grades = await response.json();
          status.textContent = grades.map(({ course, grade }) => course + ": " + grade).join(", ");
        });
      </script>`,
  );
}
