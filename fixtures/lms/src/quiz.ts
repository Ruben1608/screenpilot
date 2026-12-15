export interface Question {
  /** The form field name. */
  name: string;
  text: string;
  options: string[];
  answer: string;
  /** What the planted bug accepts in place of `answer`. */
  buggyAnswer?: string;
}

export const QUESTIONS: Question[] = [
  { name: "q1", text: "What is the capital of France?", options: ["Rome", "Paris", "Madrid"], answer: "Paris" },
  { name: "q2", text: "What is 7 × 8?", options: ["54", "56", "63"], answer: "56" },
  {
    name: "q3",
    text: "What is the chemical formula of water?",
    options: ["CO2", "O2", "H2O"],
    answer: "H2O",
    buggyAnswer: "CO2",
  },
];

/** Counts the correct answers. With `bugs` on, the last question has the wrong answer key. */
export function score(answers: URLSearchParams, bugs: boolean): number {
  return QUESTIONS.filter((question) => {
    const key = bugs ? (question.buggyAnswer ?? question.answer) : question.answer;
    return answers.get(question.name) === key;
  }).length;
}
