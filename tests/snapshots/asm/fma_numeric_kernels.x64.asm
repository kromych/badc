
fma_numeric_kernels.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<main>:
               	subq	$0x98, %rsp
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movsd	<rip>, %xmm3
               	movsd	<rip>, %xmm4
               	movsd	<rip>, %xmm5
               	movapd	%xmm4, %xmm2
               	vfmadd231sd	%xmm1, %xmm5, %xmm2 # xmm2 = (xmm5 * xmm1) + xmm2
               	vfmadd213sd	%xmm3, %xmm1, %xmm2 # xmm2 = (xmm1 * xmm2) + xmm3
               	vfmadd213sd	%xmm1, %xmm1, %xmm2 # xmm2 = (xmm1 * xmm2) + xmm1
               	vfmadd213sd	%xmm0, %xmm1, %xmm2 # xmm2 = (xmm1 * xmm2) + xmm0
               	vsubsd	<rip>, %xmm2, %xmm2
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	comisd	%xmm2, %xmm14
               	jbe	<addr>
               	vxorpd	<rip>, %xmm2, %xmm2
               	movsd	<rip>, %xmm6
               	comisd	%xmm2, %xmm6
               	ja	<addr>
               	movl	$0x1, %eax
               	addq	$0x98, %rsp
               	retq
               	movq	%rax, %xmm2
               	vfmadd213sd	%xmm4, %xmm5, %xmm2 # xmm2 = (xmm5 * xmm2) + xmm4
               	movq	%rax, %xmm15
               	vfmadd132sd	%xmm15, %xmm3, %xmm2 # xmm2 = (xmm2 * xmm15) + xmm3
               	movq	%rax, %xmm15
               	vfmadd132sd	%xmm15, %xmm1, %xmm2 # xmm2 = (xmm2 * xmm15) + xmm1
               	movq	%rax, %xmm15
               	vfmadd132sd	%xmm15, %xmm0, %xmm2 # xmm2 = (xmm2 * xmm15) + xmm0
               	vsubsd	%xmm0, %xmm2, %xmm1
               	movq	%rax, %xmm14
               	comisd	%xmm1, %xmm14
               	jbe	<addr>
               	vxorpd	<rip>, %xmm1, %xmm1
               	comisd	%xmm1, %xmm6
               	ja	<addr>
               	movl	$0x2, %eax
               	addq	$0x98, %rsp
               	retq
               	movsd	%xmm0, 0x10(%rsi)
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x3, %eax
               	jge	<addr>
               	leaq	(%rsp), %rcx
               	imulq	$0x18, %rax, %rsi
               	addq	%rsi, %rcx
               	leaq	(%rax,%rax,2), %rdx
               	leaq	0x1(%rdx), %rdi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rdi, %xmm0
               	movsd	%xmm0, (%rcx)
               	leaq	0x48(%rsp), %rdi
               	addq	%rdi, %rsi
               	testl	%eax, %eax
               	jne	<addr>
               	movabsq	$0x3ff0000000000000, %r11 # imm = 0x3FF0000000000000
               	movq	%r11, %xmm0
               	movsd	%xmm0, (%rsi)
               	leaq	0x2(%rdx), %rdi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rdi, %xmm0
               	movsd	%xmm0, 0x8(%rcx)
               	cmpl	$0x1, %eax
               	jne	<addr>
               	movabsq	$0x3ff0000000000000, %r11 # imm = 0x3FF0000000000000
               	movq	%r11, %xmm0
               	movsd	%xmm0, 0x8(%rsi)
               	addq	$0x3, %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rdx, %xmm0
               	movsd	%xmm0, 0x10(%rcx)
               	cmpl	$0x2, %eax
               	jne	<addr>
               	movabsq	$0x3ff0000000000000, %r11 # imm = 0x3FF0000000000000
               	movq	%r11, %xmm0
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	movsd	<rip>, %xmm2
               	movsd	0x48(%rsp), %xmm4
               	movsd	0x60(%rsp), %xmm5
               	movsd	0x78(%rsp), %xmm6
               	movsd	0x50(%rsp), %xmm7
               	movsd	0x68(%rsp), %xmm8
               	movsd	0x80(%rsp), %xmm9
               	movsd	0x58(%rsp), %xmm10
               	movsd	0x70(%rsp), %xmm11
               	movsd	0x88(%rsp), %xmm12
               	leaq	(%rsp), %rax
               	xorps	%xmm0, %xmm0
               	imulq	$0x18, %rcx, %rdx
               	addq	%rdx, %rax
               	movsd	(%rax), %xmm3
               	movapd	%xmm0, %xmm1
               	vfmadd231sd	%xmm4, %xmm3, %xmm1 # xmm1 = (xmm3 * xmm4) + xmm1
               	vfmadd231sd	0x8(%rax), %xmm5, %xmm1 # xmm1 = (xmm5 * mem) + xmm1
               	vfmadd231sd	0x10(%rax), %xmm6, %xmm1 # xmm1 = (xmm6 * mem) + xmm1
               	subsd	%xmm3, %xmm1
               	comisd	%xmm1, %xmm0
               	jbe	<addr>
               	vxorpd	<rip>, %xmm1, %xmm1
               	nop
               	comisd	%xmm1, %xmm2
               	jbe	<addr>
               	movapd	%xmm7, %xmm1
               	vfmadd132sd	(%rax), %xmm0, %xmm1 # xmm1 = (xmm1 * mem) + xmm0
               	movsd	0x8(%rax), %xmm3
               	vfmadd231sd	%xmm8, %xmm3, %xmm1 # xmm1 = (xmm3 * xmm8) + xmm1
               	vfmadd231sd	0x10(%rax), %xmm9, %xmm1 # xmm1 = (xmm9 * mem) + xmm1
               	subsd	%xmm3, %xmm1
               	comisd	%xmm1, %xmm0
               	jbe	<addr>
               	vxorpd	<rip>, %xmm1, %xmm1
               	comisd	%xmm1, %xmm2
               	jbe	<addr>
               	movapd	%xmm10, %xmm1
               	vfmadd132sd	(%rax), %xmm0, %xmm1 # xmm1 = (xmm1 * mem) + xmm0
               	vfmadd231sd	0x8(%rax), %xmm11, %xmm1 # xmm1 = (xmm11 * mem) + xmm1
               	movsd	0x10(%rax), %xmm3
               	vfmadd231sd	%xmm12, %xmm3, %xmm1 # xmm1 = (xmm3 * xmm12) + xmm1
               	subsd	%xmm3, %xmm1
               	nopl	(%rax)
               	comisd	%xmm1, %xmm0
               	jbe	<addr>
               	vxorpd	<rip>, %xmm1, %xmm1
               	comisd	%xmm1, %xmm2
               	jbe	<addr>
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x3, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movsd	0x18(%rsp), %xmm0
               	movsd	0x10(%rsp), %xmm1
               	movq	%rax, %xmm15
               	vfmadd213sd	%xmm15, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm0) + xmm15
               	movsd	0x20(%rsp), %xmm2
               	movsd	0x28(%rsp), %xmm1
               	vfmadd231sd	%xmm1, %xmm2, %xmm0 # xmm0 = (xmm2 * xmm1) + xmm0
               	movsd	0x40(%rsp), %xmm2
               	vfmadd231sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm2) + xmm0
               	vsubsd	<rip>, %xmm0, %xmm0
               	movq	%rax, %xmm14
               	comisd	%xmm0, %xmm14
               	jbe	<addr>
               	vxorpd	<rip>, %xmm0, %xmm0
               	movsd	<rip>, %xmm1
               	comisd	%xmm0, %xmm1
               	ja	<addr>
               	movl	$0x4, %eax
               	addq	$0x98, %rsp
               	retq
               	addq	$0x98, %rsp
               	retq
               	movl	$0x3, %eax
               	addq	$0x98, %rsp
               	retq
