
string_memmem.aarch64:	file format elf64-littleaarch64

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
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x3                // =3
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x4                // =4
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0xb                // =11
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0xb                // =11
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	cmp	x1, x0
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0xb                // =11
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x3                // =3
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x2, x0, #0x8
               	cmp	x1, x2
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0xb                // =11
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x2                // =2
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	cmp	x1, x0
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0xb                // =11
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x3                // =3
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x2, x0, #0x1
               	cmp	x1, x2
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0xb                // =11
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x2, x0, #0x2
               	cmp	x1, x2
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0xb                // =11
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x2                // =2
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0x8                // =8
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x7                // =7
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x2
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x4                // =4
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x3                // =3
               	bl	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x1
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x4                // =4
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x2                // =2
               	bl	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x3                // =3
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x2                // =2
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0xc                // =12
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x4                // =4
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x2                // =2
               	bl	<addr>
               	cbnz	x0, <addr>
               	mov	x0, #0x11               // =17
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x1                // =1
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	cbnz	x0, <addr>
               	mov	x0, #0xd                // =13
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x1                // =1
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0xe                // =14
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0xb                // =11
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	cmp	x1, x0
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x0                // =0
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
