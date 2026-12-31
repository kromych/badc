
fn_type_typedef_ptr.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<cr_init>:
               	mov	x1, #0x7                // =7
               	str	w1, [x0]
               	str	x2, [x0, #0x8]
               	ret

<inc>:
               	add	x0, x0, #0x1
               	ret

<apply>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x2, x0
               	mov	x9, x2
               	mov	x0, x1
               	ldp	x29, x30, [sp], #0x10
               	br	x9

<apply2>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x2, x0
               	mov	x9, x2
               	mov	x0, x1
               	ldp	x29, x30, [sp], #0x10
               	br	x9

<deref_call>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	ldr	x2, [x0]
               	mov	x9, x2
               	mov	x0, x1
               	ldp	x29, x30, [sp], #0x10
               	br	x9

<grouped>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x2, x0
               	mov	x9, x2
               	mov	x0, x1
               	ldp	x29, x30, [sp], #0x10
               	br	x9

<via_alias>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x2, x0
               	mov	x9, x2
               	mov	x0, x1
               	ldp	x29, x30, [sp], #0x10
               	br	x9

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x0, #0x2a               // =42
               	adrp	x1, <page>
               	str	x0, [x1, #0x30]
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	mov	x0, #0x6                // =6
               	blr	x1
               	cmp	w0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
