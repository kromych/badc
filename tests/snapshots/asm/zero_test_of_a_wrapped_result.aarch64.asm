
zero_test_of_a_wrapped_result.aarch64:	file format elf64-littleaarch64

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

<add_nz>:
               	add	x0, x0, x1
               	cbz	w0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<sub_z>:
               	sub	x0, x0, x1
               	cbnz	w0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<mul_nz>:
               	mul	x0, x0, x1
               	cbz	w0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<uadd_nz>:
               	add	x0, x0, x1
               	cbz	w0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<umul_z>:
               	mul	x0, x0, x1
               	cbnz	w0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<neg_nz>:
               	neg	x0, x0
               	cbz	w0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x10]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x18]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x20]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x28]
               	ldr	x2, [sp]
               	mov	x0, #-0x80000000        // =-2147483648
               	mov	x1, #-0x80000000        // =-2147483648
               	blr	x2
               	cbz	w0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x2, [sp]
               	mov	x0, #0x7fffffff         // =2147483647
               	mov	x1, #0x1                // =1
               	blr	x2
               	cmp	w0, #0x1
               	b.ne	<addr>
               	ldr	x2, [sp]
               	mov	x0, #0x3                // =3
               	mov	x1, #-0x3               // =-3
               	blr	x2
               	cbnz	w0, <addr>
               	ldr	x2, [sp]
               	mov	x0, #0x1                // =1
               	mov	x1, #0x2                // =2
               	blr	x2
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x2, [sp, #0x8]
               	mov	x0, #-0x80000000        // =-2147483648
               	mov	x1, #-0x80000000        // =-2147483648
               	blr	x2
               	cmp	w0, #0x1
               	b.ne	<addr>
               	ldr	x2, [sp, #0x8]
               	mov	x0, #-0x80000000        // =-2147483648
               	mov	x1, #0x7fffffff         // =2147483647
               	blr	x2
               	cbz	w0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x2, [sp, #0x8]
               	mov	x0, #0x0                // =0
               	mov	x1, #-0x80000000        // =-2147483648
               	blr	x2
               	cbz	w0, <addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x2, [sp, #0x10]
               	mov	x0, #0x10000            // =65536
               	mov	x1, #0x10000            // =65536
               	blr	x2
               	cbnz	w0, <addr>
               	ldr	x2, [sp, #0x10]
               	mov	x0, #0x3                // =3
               	mov	x1, #0x5                // =5
               	blr	x2
               	cmp	w0, #0x1
               	b.ne	<addr>
               	ldr	x2, [sp, #0x10]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x7                // =7
               	blr	x2
               	cbz	w0, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x2, [sp, #0x18]
               	mov	x0, #0x80000000         // =2147483648
               	mov	x1, #0x80000000         // =2147483648
               	blr	x2
               	cbnz	w0, <addr>
               	ldr	x2, [sp, #0x18]
               	mov	x0, #0x1                // =1
               	mov	x1, #0xffffffff         // =4294967295
               	blr	x2
               	cbz	w0, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x2, [sp, #0x18]
               	mov	x0, #0x1                // =1
               	mov	x1, #0x2                // =2
               	blr	x2
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x2, [sp, #0x20]
               	mov	x0, #0x10000            // =65536
               	mov	x1, #0x10000            // =65536
               	blr	x2
               	cmp	w0, #0x1
               	b.ne	<addr>
               	ldr	x2, [sp, #0x20]
               	mov	x0, #0x3                // =3
               	mov	x1, #0x5                // =5
               	blr	x2
               	cbz	w0, <addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x1, [sp, #0x28]
               	mov	x0, #0x0                // =0
               	blr	x1
               	cbnz	w0, <addr>
               	ldr	x1, [sp, #0x28]
               	mov	x0, #-0x80000000        // =-2147483648
               	blr	x1
               	cmp	w0, #0x1
               	b.ne	<addr>
               	ldr	x1, [sp, #0x28]
               	mov	x0, #0x5                // =5
               	blr	x1
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
