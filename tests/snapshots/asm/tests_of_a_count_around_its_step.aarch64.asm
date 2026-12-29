
tests_of_a_count_around_its_step.aarch64:	file format elf64-littleaarch64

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

<narrow_before>:
               	mov	x2, #0x0                // =0
               	subs	w0, w0, #0x1
               	b.lt	<addr>
               	add	x2, x2, x2, lsl #1
               	ldr	w3, [x1], #0x4
               	add	x2, x2, x3
               	subs	w0, w0, #0x1
               	b.ge	<addr>
               	add	x0, x2, x0
               	ret

<narrow_until>:
               	mov	x2, #0x0                // =0
               	add	x2, x2, x2, lsl #1
               	ldr	w3, [x1], #0x4
               	add	x2, x2, x3
               	subs	w0, w0, #0x1
               	b.ge	<addr>
               	add	x0, x2, x0
               	ret

<narrow_sign>:
               	mov	x2, #0x0                // =0
               	subs	w0, w0, #0x1
               	b.mi	<addr>
               	add	x2, x2, x2, lsl #1
               	ldr	w3, [x1], #0x4
               	add	x2, x2, x3
               	subs	w0, w0, #0x1
               	b.pl	<addr>
               	add	x0, x2, x0
               	ret

<narrow_kept>:
               	mov	x2, #0x0                // =0
               	sub	x3, x0, #0x1
               	cmp	w0, #0x0
               	b.le	<addr>
               	add	x2, x2, x2, lsl #1
               	ldr	w4, [x1], #0x4
               	add	x2, x2, x4
               	add	x2, x2, x0
               	mov	x0, x3
               	sub	x3, x0, #0x1
               	cmp	w0, #0x0
               	b.gt	<addr>
               	add	x0, x2, x0
               	ret

<narrow_once>:
               	sub	x0, x0, #0x1
               	mov	x17, #0x7fffffff        // =2147483647
               	cmp	w0, w17
               	b.lo	<addr>
               	cmp	w0, #0x0
               	mov	x16, #0x1               // =1
               	mov	x17, #0x2               // =2
               	csel	x0, x16, x17, lt
               	ret
               	cmp	w0, #0x0
               	mov	x16, #0x3               // =3
               	mov	x17, #0x4               // =4
               	csel	x0, x16, x17, lt
               	ret

<narrow_is_right>:
               	stp	x20, x21, [sp, #-0x40]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x29, x30, [sp, #0x30]
               	add	x29, sp, #0x30
               	sxtw	x24, w0
               	mov	x23, x1
               	cmp	w24, #0x0
               	csel	x22, x24, xzr, gt
               	mov	x2, #0x0                // =0
               	mov	x21, x2
               	mov	x20, x2
               	cmp	w2, w22
               	b.hs	<addr>
               	add	x1, x20, x20, lsl #1
               	ldr	w3, [x23, x2, lsl #2]
               	add	x20, x1, x3
               	add	x1, x21, x21, lsl #1
               	add	x1, x1, x3
               	sub	x3, x22, x2
               	add	x21, x1, x3
               	add	x2, x2, #0x1
               	cmp	w2, w22
               	b.lo	<addr>
               	sub	x0, x24, #0x1
               	cmp	w24, #0x0
               	mov	x16, #-0x1              // =-1
               	csel	x25, x16, x0, gt
               	mov	x0, x24
               	mov	x1, x23
               	bl	<addr>
               	add	x1, x20, x25
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	mov	x0, x24
               	mov	x1, x23
               	bl	<addr>
               	cmp	w24, #0x0
               	csel	x1, xzr, x24, gt
               	add	x1, x21, x1
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	mov	x0, x24
               	mov	x1, x23
               	bl	<addr>
               	add	x1, x20, x20, lsl #1
               	ldr	w2, [x23, x22, lsl #2]
               	add	x1, x1, x2
               	add	x1, x1, x25
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	mov	x0, x24
               	bl	<addr>
               	cmp	w24, #0x0
               	b.le	<addr>
               	mov	x1, #0x4                // =4
               	cmp	w0, w1
               	cset	x0, eq
               	ldp	x29, x30, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	sub	x1, x24, #0x1
               	cmp	w1, #0x0
               	mov	x16, #0x1               // =1
               	mov	x17, #0x2               // =2
               	csel	x1, x16, x17, lt
               	b	<addr>

<wide_before>:
               	mov	x2, #0x0                // =0
               	subs	x0, x0, #0x1
               	b.lt	<addr>
               	add	x2, x2, x2, lsl #1
               	ldr	w3, [x1], #0x4
               	add	x2, x2, x3
               	subs	x0, x0, #0x1
               	b.ge	<addr>
               	add	x0, x2, x0
               	ret

<wide_until>:
               	mov	x2, #0x0                // =0
               	add	x2, x2, x2, lsl #1
               	ldr	w3, [x1], #0x4
               	add	x2, x2, x3
               	subs	x0, x0, #0x1
               	b.ge	<addr>
               	add	x0, x2, x0
               	ret

<wide_sign>:
               	mov	x2, #0x0                // =0
               	subs	x0, x0, #0x1
               	b.mi	<addr>
               	add	x2, x2, x2, lsl #1
               	ldr	w3, [x1], #0x4
               	add	x2, x2, x3
               	subs	x0, x0, #0x1
               	b.pl	<addr>
               	add	x0, x2, x0
               	ret

<wide_kept>:
               	mov	x2, #0x0                // =0
               	sub	x3, x0, #0x1
               	cmp	x0, #0x0
               	b.le	<addr>
               	add	x2, x2, x2, lsl #1
               	ldr	w4, [x1], #0x4
               	add	x2, x2, x4
               	add	x2, x2, x0
               	mov	x0, x3
               	sub	x3, x0, #0x1
               	cmp	x0, #0x0
               	b.gt	<addr>
               	add	x0, x2, x0
               	ret

<wide_once>:
               	sub	x0, x0, #0x1
               	mov	x17, #0x7fffffffffffffff // =9223372036854775807
               	cmp	x0, x17
               	b.lo	<addr>
               	cmp	x0, #0x0
               	mov	x16, #0x1               // =1
               	mov	x17, #0x2               // =2
               	csel	x0, x16, x17, lt
               	ret
               	cmp	x0, #0x0
               	mov	x16, #0x3               // =3
               	mov	x17, #0x4               // =4
               	csel	x0, x16, x17, lt
               	ret

<wide_is_right>:
               	stp	x20, x21, [sp, #-0x40]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x29, x30, [sp, #0x30]
               	add	x29, sp, #0x30
               	mov	x24, x0
               	mov	x23, x1
               	cmp	x24, #0x0
               	csel	x22, x24, xzr, gt
               	mov	x2, #0x0                // =0
               	mov	x21, x2
               	mov	x20, x2
               	cmp	w2, w22
               	b.hs	<addr>
               	add	x1, x20, x20, lsl #1
               	ldr	w3, [x23, x2, lsl #2]
               	add	x20, x1, x3
               	add	x1, x21, x21, lsl #1
               	add	x1, x1, x3
               	sub	x3, x22, x2
               	add	x21, x1, x3
               	add	x2, x2, #0x1
               	cmp	w2, w22
               	b.lo	<addr>
               	sub	x0, x24, #0x1
               	cmp	x24, #0x0
               	mov	x16, #-0x1              // =-1
               	csel	x25, x16, x0, gt
               	mov	x0, x24
               	mov	x1, x23
               	bl	<addr>
               	add	x1, x20, x25
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	mov	x0, x24
               	mov	x1, x23
               	bl	<addr>
               	cmp	x24, #0x0
               	csel	x1, xzr, x24, gt
               	add	x1, x21, x1
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	mov	x0, x24
               	mov	x1, x23
               	bl	<addr>
               	add	x1, x20, x20, lsl #1
               	ldr	w2, [x23, w22, uxtw #2]
               	add	x1, x1, x2
               	add	x1, x1, x25
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	mov	x0, x24
               	bl	<addr>
               	cmp	x24, #0x0
               	b.le	<addr>
               	mov	x1, #0x4                // =4
               	cmp	w0, w1
               	cset	x0, eq
               	ldp	x29, x30, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	sub	x1, x24, #0x1
               	cmp	x1, #0x0
               	mov	x16, #0x1               // =1
               	mov	x17, #0x2               // =2
               	csel	x1, x16, x17, lt
               	b	<addr>

<main>:
               	stp	x20, x21, [sp, #-0x30]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16]
               	movi	v1.4s, #0x4
               	mov	x16, #0x9e37            // =40503
               	dup	v2.4s, w16
               	movi	v3.4s, #0x7
               	mul	v4.4s, v0.4s, v2.4s
               	add	v4.4s, v4.4s, v3.4s
               	str	q4, [x1, x0]
               	add	v0.4s, v0.4s, v1.4s
               	add	x0, x0, #0x10
               	cmp	x0, #0x140
               	b.ne	<addr>
               	mov	x21, #-0x3              // =-3
               	adrp	x22, <page>
               	add	x22, x22, <lo12>
               	mov	x0, x21
               	mov	x1, x22
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, x21
               	mov	x1, x22
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x0                // =0
               	mov	x20, x0
               	cmp	w0, w21
               	b.ge	<addr>
               	add	x1, x20, x20, lsl #1
               	ldr	w2, [x22, x0, lsl #2]
               	add	x20, x1, x2
               	add	x0, x0, #0x1
               	cmp	w0, w21
               	b.lt	<addr>
               	sub	x0, x21, #0x1
               	cmp	w21, #0x0
               	mov	x16, #0xffffffff        // =4294967295
               	csel	x23, x16, x0, gt
               	mov	x0, x21
               	mov	x1, x22
               	bl	<addr>
               	add	x20, x20, x23
               	cmp	w0, w20
               	b.ne	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	bl	<addr>
               	cmp	w0, w20
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x46
               	b.lt	<addr>
               	mov	x0, #-0x80000000        // =-2147483648
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #-0x7fffffff        // =-2147483647
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	mov	x0, #-0x8000000000000000 // =-9223372036854775808
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #-0x7fffffffffffffff // =-9223372036854775807
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	mov	x0, #-0x7fffffff        // =-2147483647
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #-0x80000000        // =-2147483648
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
