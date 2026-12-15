
math_classify_type_generic.x64:	file format elf64-x86-64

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
               	subq	$0x88, %rsp
               	movl	$0x400000, 0x20(%rsp)   # imm = 0x400000
               	movl	$0x800000, 0x28(%rsp)   # imm = 0x800000
               	movl	$0x7fc00000, 0x30(%rsp) # imm = 0x7FC00000
               	movl	$0x80000000, 0x38(%rsp) # imm = 0x80000000
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x40(%rsp)
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x48(%rsp)
               	movsd	0x48(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rax
               	movabsq	$0x7fe0000000000000, %r11 # imm = 0x7FE0000000000000
               	cmpq	%r11, %rax
               	jae	<addr>
               	movsd	0x40(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rax
               	movabsq	$0x7fe0000000000000, %r11 # imm = 0x7FE0000000000000
               	cmpq	%r11, %rax
               	jb	<addr>
               	movl	$0x7f800000, 0x18(%rsp) # imm = 0x7F800000
               	movl	0x18(%rsp), %eax
               	andq	$0x7fffffff, %rax       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rax         # imm = 0x800000
               	cmpq	$0x7f000000, %rax       # imm = 0x7F000000
               	jb	<addr>
               	movl	$0x7fc00000, 0x18(%rsp) # imm = 0x7FC00000
               	movl	0x18(%rsp), %eax
               	andq	$0x7fffffff, %rax       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rax         # imm = 0x800000
               	cmpq	$0x7f000000, %rax       # imm = 0x7F000000
               	jae	<addr>
               	movl	$0x1, %eax
               	addq	$0x88, %rsp
               	retq
               	movl	$0x3f800000, 0x18(%rsp) # imm = 0x3F800000
               	movl	0x18(%rsp), %eax
               	andq	$0x7fffffff, %rax       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rax         # imm = 0x800000
               	cmpq	$0x7f000000, %rax       # imm = 0x7F000000
               	jae	<addr>
               	movss	0x28(%rsp), %xmm0
               	movss	%xmm0, 0x18(%rsp)
               	movl	0x18(%rsp), %eax
               	andq	$0x7fffffff, %rax       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rax         # imm = 0x800000
               	cmpq	$0x7f000000, %rax       # imm = 0x7F000000
               	jae	<addr>
               	movss	0x20(%rsp), %xmm0
               	movss	%xmm0, 0x18(%rsp)
               	movl	0x18(%rsp), %eax
               	andq	$0x7fffffff, %rax       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rax         # imm = 0x800000
               	cmpq	$0x7f000000, %rax       # imm = 0x7F000000
               	jae	<addr>
               	movl	$0x2, %eax
               	addq	$0x88, %rsp
               	retq
               	movss	0x20(%rsp), %xmm0
               	movss	%xmm0, 0x18(%rsp)
               	movl	0x18(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0x3, %eax
               	addq	$0x88, %rsp
               	retq
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	je	<addr>
               	cmpl	$0x800000, %eax         # imm = 0x800000
               	jae	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movss	0x20(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	ja	<addr>
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	je	<addr>
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	cmpq	%r11, %rax
               	jb	<addr>
               	movsd	0x40(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	jbe	<addr>
               	movl	$0x4, %eax
               	addq	$0x88, %rsp
               	retq
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	je	<addr>
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	jae	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movss	0x38(%rsp), %xmm0
               	movss	%xmm0, 0x18(%rsp)
               	movl	0x18(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	ja	<addr>
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	je	<addr>
               	cmpl	$0x800000, %eax         # imm = 0x800000
               	jae	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movss	0x30(%rsp), %xmm0
               	movss	%xmm0, 0x18(%rsp)
               	movl	0x18(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jbe	<addr>
               	movss	0x30(%rsp), %xmm0
               	movss	%xmm0, 0x18(%rsp)
               	movl	0x18(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	je	<addr>
               	movss	0x30(%rsp), %xmm0
               	movss	%xmm0, 0x18(%rsp)
               	movl	0x18(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jb	<addr>
               	movss	0x20(%rsp), %xmm0
               	movss	%xmm0, 0x18(%rsp)
               	movl	0x18(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jb	<addr>
               	movl	$0x5, %eax
               	addq	$0x88, %rsp
               	retq
               	movss	0x38(%rsp), %xmm0
               	movss	%xmm0, 0x18(%rsp)
               	movl	0x18(%rsp), %eax
               	shrq	$0x1f, %rax
               	testl	%eax, %eax
               	je	<addr>
               	movss	0x28(%rsp), %xmm0
               	movss	%xmm0, 0x18(%rsp)
               	movl	0x18(%rsp), %eax
               	shrq	$0x1f, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	movss	0x20(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0
               	movss	%xmm0, 0x18(%rsp)
               	movl	0x18(%rsp), %eax
               	shrq	$0x1f, %rax
               	testl	%eax, %eax
               	je	<addr>
               	movq	$0x3fff, 0x18(%rsp)     # imm = 0x3FFF
               	movzwq	0x18(%rsp), %rax
               	movl	%eax, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	cmpl	$0x1, %eax
               	setb	%al
               	movzbq	%al, %rax
               	orl	%eax, %ecx
               	shlq	$0x30, %rcx
               	movabsq	$0x1000000000000, %r11  # imm = 0x1000000000000
               	movq	%rcx, %rax
               	subq	%r11, %rax
               	movabsq	$0x7ffe000000000000, %r11 # imm = 0x7FFE000000000000
               	cmpq	%r11, %rax
               	jae	<addr>
               	movq	$0x7fff, 0x18(%rsp)     # imm = 0x7FFF
               	movzwq	0x18(%rsp), %rax
               	movl	%eax, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	cmpl	$0x1, %eax
               	setb	%al
               	movzbq	%al, %rax
               	orl	%eax, %ecx
               	shlq	$0x30, %rcx
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rcx, %rax
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movq	$0x3fff, 0x18(%rsp)     # imm = 0x3FFF
               	movzwq	0x18(%rsp), %rax
               	shrq	$0xf, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x88, %rsp
               	retq
               	movss	0x30(%rsp), %xmm0
               	movss	%xmm0, 0x18(%rsp)
               	movl	0x18(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jbe	<addr>
               	movss	0x30(%rsp), %xmm0
               	ucomiss	<rip>, %xmm0
               	jnp	<addr>
               	movsd	0x48(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jnp	<addr>
               	movl	$0x9, %eax
               	addq	$0x88, %rsp
               	retq
               	leaq	(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movb	$-0x80, 0x7(%rsp)
               	movq	(%rsp), %rdx
               	xorl	%eax, %eax
               	movq	%rax, 0x18(%rsp)
               	movq	%rdx, %rcx
               	shrq	$0x3f, %rcx
               	testl	%ecx, %ecx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x30, %rcx
               	shlq	%rdx
               	testq	%rdx, %rdx
               	setne	%dl
               	movzbq	%dl, %rdx
               	orq	%rdx, %rcx
               	movabsq	$0x1000000000000, %r11  # imm = 0x1000000000000
               	cmpq	%r11, %rcx
               	jb	<addr>
               	movq	%rax, 0x18(%rsp)
               	addq	$0x88, %rsp
               	retq
               	movl	$0xa, %eax
               	addq	$0x88, %rsp
               	retq
               	movl	$0x8, %eax
               	addq	$0x88, %rsp
               	retq
               	movl	$0x6, %eax
               	addq	$0x88, %rsp
               	retq
