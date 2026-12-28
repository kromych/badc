
pointer_difference_wide.aarch64:	file format elf64-littleaarch64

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

<d12>:
               	sub	x0, x0, x1
               	asr	x0, x0, #2
               	mov	x17, #0xaaab            // =43691
               	movk	x17, #0xaaaa, lsl #16
               	movk	x17, #0xaaaa, lsl #32
               	movk	x17, #0xaaaa, lsl #48
               	mul	x0, x0, x17
               	ret

<d16>:
               	sub	x0, x0, x1
               	asr	x0, x0, #4
               	ret

<d4>:
               	sub	x0, x0, x1
               	asr	x0, x0, #2
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x80]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	mov	x0, #0x100000000000     // =17592186044416
               	str	x0, [sp, #0x68]
               	ldr	x20, [sp, #0x68]
               	mov	x17, #0x600000000       // =25769803776
               	add	x3, x20, x17
               	mov	x17, #0x800000000       // =34359738368
               	add	x21, x20, x17
               	mov	x17, #0x3ffffffffc      // =274877906940
               	add	x22, x20, x17
               	add	x0, sp, #0x38
               	add	x1, x0, #0x24
               	sub	x2, x1, x0
               	asr	x2, x2, #2
               	mov	x17, #0xaaab            // =43691
               	movk	x17, #0xaaaa, lsl #16
               	movk	x17, #0xaaaa, lsl #32
               	movk	x17, #0xaaaa, lsl #48
               	mul	x2, x2, x17
               	cmp	x2, #0x3
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	sub	x0, x0, x1
               	asr	x0, x0, #2
               	mov	x17, #0xaaab            // =43691
               	movk	x17, #0xaaaa, lsl #16
               	movk	x17, #0xaaaa, lsl #32
               	movk	x17, #0xaaaa, lsl #48
               	mul	x0, x0, x17
               	cmn	x0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	str	x3, [sp, #0x28]
               	mov	x0, x3
               	mov	x1, x20
               	bl	<addr>
               	ldr	x3, [sp, #0x28]
               	mov	x17, #0x80000000        // =2147483648
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, x20
               	mov	x1, x3
               	bl	<addr>
               	mov	x17, #-0x80000000       // =-2147483648
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, x21
               	mov	x1, x20
               	bl	<addr>
               	mov	x17, #0x80000000        // =2147483648
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, x20
               	mov	x1, x21
               	bl	<addr>
               	mov	x17, #-0x80000000       // =-2147483648
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, x22
               	mov	x1, x20
               	bl	<addr>
               	mov	x17, #0xfffffffff       // =68719476735
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, x20
               	mov	x1, x22
               	bl	<addr>
               	mov	x17, #-0xfffffffff      // =-68719476735
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
