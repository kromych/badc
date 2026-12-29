
two_d_float_array_partial_init.x64:	file format elf64-x86-64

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
               	pushq	%rax
               	xorl	%ecx, %ecx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r8 # <addr>
               	movq	%rcx, %rax
               	movq	%rax, %rsi
               	shlq	$0x4, %rsi
               	leaq	(%r8,%rsi), %rdx
               	movss	(%rdx), %xmm0
               	addq	%rdi, %rsi
               	movss	(%rsi), %xmm1
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movl	$0x1, %r10d
               	movss	0x4(%rdx), %xmm0
               	movss	0x4(%rsi), %xmm1
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movl	$0x2, %r10d
               	movss	0x8(%rdx), %xmm0
               	movss	0x8(%rsi), %xmm1
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movl	$0x3, %r9d
               	movss	0xc(%rdx), %xmm0
               	movss	0xc(%rsi), %xmm1
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0xc, %eax
               	jl	<addr>
               	xorps	%xmm0, %xmm0
               	movss	<rip>, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	addss	%xmm1, %xmm0
               	movss	<rip>, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	addss	%xmm1, %xmm0
               	movss	<rip>, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	addss	%xmm1, %xmm0
               	movss	<rip>, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	addss	%xmm1, %xmm0
               	movss	<rip>, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	addss	%xmm1, %xmm0
               	movss	<rip>, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	addss	%xmm1, %xmm0
               	movss	<rip>, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	addss	%xmm1, %xmm0
               	movss	<rip>, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	addss	%xmm1, %xmm0
               	movss	<rip>, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	addss	%xmm1, %xmm0
               	movss	<rip>, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	addss	%xmm1, %xmm0
               	movss	<rip>, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	addss	%xmm1, %xmm0
               	movss	<rip>, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	addss	%xmm1, %xmm0
               	xorps	%xmm1, %xmm1
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	(%rax), %rdi
               	cvtss2sd	%xmm0, %xmm0
               	leaq	<rip>, %rsi # <addr>
               	movb	$0x1, %al
               	callq	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
               	movq	%r9, %rcx
               	movq	<rip>, %rdx # <addr>
               	movq	(%rdx), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movq	%rax, %rdx
               	shlq	$0x4, %rdx
               	addq	%rdx, %rsi
               	movss	(%rsi,%rcx,4), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	leaq	<rip>, %rsi # <addr>
               	addq	%rsi, %rdx
               	movss	(%rdx,%rcx,4), %xmm1
               	cvtss2sd	%xmm1, %xmm1
               	movq	%rax, %rdx
               	leaq	<rip>, %rsi # <addr>
               	movb	$0x2, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	movq	%r10, %rcx
               	jmp	<addr>
               	movq	%r10, %rcx
               	jmp	<addr>
