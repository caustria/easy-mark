export type DocumentHeading = {
  level: number;
  text: string;
  slug: string;
  offset: number;
  line: number;
  children: DocumentHeading[];
};

export type DocumentAnalysis = {
  documentId: string | null;
  format: "markdown" | "mdx" | "html" | "text" | null;
  html: string;
  headings: DocumentHeading[];
  loading: boolean;
  error: string;
};
