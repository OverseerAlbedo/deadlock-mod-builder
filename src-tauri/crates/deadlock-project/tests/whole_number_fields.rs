//! The whole numbers of a project as the pages' number fields write them:
//! `src/components/wholeNumberFields.test.tsx` holds the fields to the same file.
use deadlock_project::Project;
use serde_json::Value;

#[test]
fn a_number_field_of_the_pages_writes_a_number_the_project_takes() {
    let fixture: Value = serde_json::from_str(include_str!("fixtures/whole-number-fields.json")).unwrap();
    let typed: f64 = fixture["typed"].as_str().unwrap().parse().unwrap();
    for field in fixture["project"].as_array().unwrap() {
        let field = field.as_str().unwrap();
        let mut project = serde_json::to_value(Project::default()).unwrap();
        // The number as typed is no project: nothing could be saved, checked or built.
        project[field] = typed.into();
        assert!(serde_json::from_value::<Project>(project.clone()).is_err(), "{field}");
        project[field] = fixture["saved"].clone();
        serde_json::from_value::<Project>(project).unwrap().validate(false).unwrap();
    }
}
