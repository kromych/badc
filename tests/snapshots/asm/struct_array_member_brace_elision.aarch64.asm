
struct_array_member_brace_elision.aarch64:	file format elf64-littleaarch64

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

<main>:
               	fmov	s0, #1.00000000
               	fmov	s1, #2.00000000
               	fmov	s3, #3.00000000
               	fmov	s4, #4.00000000
               	fmov	s5, #5.00000000
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	s2, [x0]
               	fcmp	s2, s0
               	b.ne	<addr>
               	ldr	s2, [x0, #0x4]
               	fcmp	s2, s1
               	b.ne	<addr>
               	ldr	s2, [x0, #0x8]
               	fcmp	s2, s3
               	b.ne	<addr>
               	ldr	s2, [x0, #0xc]
               	fcmp	s2, s4
               	b.ne	<addr>
               	ldr	s2, [x0, #0x10]
               	fcmp	s2, s5
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	s2, [x0]
               	fcmp	s2, s0
               	b.ne	<addr>
               	ldr	s2, [x0, #0x4]
               	fcmp	s2, s1
               	b.ne	<addr>
               	ldr	s2, [x0, #0x8]
               	fcmp	s2, s3
               	b.ne	<addr>
               	ldr	s2, [x0, #0xc]
               	fcmp	s2, s4
               	b.ne	<addr>
               	ldr	s2, [x0, #0x10]
               	fcmp	s2, s5
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	s2, [x0]
               	fcmp	s2, s0
               	b.ne	<addr>
               	ldr	s2, [x0, #0x4]
               	fcmp	s2, s1
               	b.ne	<addr>
               	ldr	s2, [x0, #0x8]
               	fcmp	s2, s3
               	b.ne	<addr>
               	ldr	s2, [x0, #0xc]
               	fcmp	s2, s4
               	b.ne	<addr>
               	ldr	s2, [x0, #0x10]
               	fcmp	s2, s5
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrsw	x1, [x0]
               	cmp	w1, #0x7
               	b.ne	<addr>
               	ldr	s2, [x0, #0x4]
               	fcmp	s2, s0
               	b.ne	<addr>
               	ldr	s2, [x0, #0x8]
               	fcmp	s2, s1
               	b.ne	<addr>
               	ldr	s2, [x0, #0xc]
               	fcmp	s2, s3
               	b.ne	<addr>
               	ldr	s6, [x0, #0x10]
               	movi	d2, #0000000000000000
               	fcmp	s6, s2
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	s6, [x0]
               	fcmp	s6, s2
               	b.ne	<addr>
               	ldr	s6, [x0, #0x4]
               	fcmp	s6, s2
               	b.ne	<addr>
               	ldr	s6, [x0, #0x8]
               	fcmp	s6, s2
               	b.ne	<addr>
               	ldr	s6, [x0, #0xc]
               	fcmp	s6, s2
               	b.ne	<addr>
               	ldr	s6, [x0, #0x10]
               	fcmp	s6, s2
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	s2, [x0]
               	fcmp	s2, s0
               	b.ne	<addr>
               	ldr	s0, [x0, #0x4]
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	s0, [x0, #0x8]
               	fcmp	s0, s3
               	b.ne	<addr>
               	ldr	s0, [x0, #0xc]
               	fcmp	s0, s4
               	b.ne	<addr>
               	ldr	s0, [x0, #0x10]
               	fcmp	s0, s5
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ret
               	mov	x0, #0x0                // =0
               	ret
