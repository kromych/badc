
classification_builtins_raise_no_exception.x64:	file format elf64-x86-64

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
               	subq	$0x68, %rsp
               	movl	$0x7fa00000, (%rsp)     # imm = 0x7FA00000
               	movss	(%rsp), %xmm0
               	movss	%xmm0, 0x18(%rsp)
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movss	0x18(%rsp), %xmm0
               	movss	%xmm0, 0x10(%rsp)
               	movl	0x10(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	seta	%cl
               	movzbq	%cl, %rcx
               	movss	0x18(%rsp), %xmm0
               	movss	%xmm0, 0x10(%rsp)
               	movl	0x10(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	sete	%al
               	movzbq	%al, %rax
               	addl	%eax, %ecx
               	movss	0x18(%rsp), %xmm0
               	movss	%xmm0, 0x10(%rsp)
               	movl	0x10(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	setb	%al
               	movzbq	%al, %rax
               	addl	%eax, %ecx
               	movss	0x18(%rsp), %xmm0
               	movss	%xmm0, 0x10(%rsp)
               	movl	0x10(%rsp), %eax
               	andq	$0x7fffffff, %rax       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rax         # imm = 0x800000
               	cmpq	$0x7f000000, %rax       # imm = 0x7F000000
               	setb	%al
               	movzbq	%al, %rax
               	leal	(%rcx,%rax), %edx
               	movss	0x18(%rsp), %xmm0
               	movss	%xmm0, 0x10(%rsp)
               	movl	0x10(%rsp), %eax
               	movl	%eax, %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	$0x1, %edi
               	shrq	$0x1f, %rax
               	shll	%eax
               	movl	%edi, %esi
               	subl	%eax, %esi
               	imull	%esi, %ecx
               	addl	%edx, %ecx
               	movss	0x18(%rsp), %xmm0
               	movss	%xmm0, 0x10(%rsp)
               	movl	0x10(%rsp), %eax
               	shrq	$0x1f, %rax
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	addl	%eax, %ecx
               	movss	0x18(%rsp), %xmm0
               	movss	%xmm0, 0x10(%rsp)
               	movl	0x10(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jbe	<addr>
               	movq	%rdi, %rax
               	cmpl	$0x1, %eax
               	sete	%al
               	movzbq	%al, %rax
               	addl	%ecx, %eax
               	cmpl	$0x2, %eax
               	jne	<addr>
               	movsd	0x20(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rax
               	seta	%al
               	movzbq	%al, %rax
               	movsd	0x20(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %eax
               	movsd	0x20(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %eax
               	movsd	0x20(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rcx
               	movabsq	$0x7fe0000000000000, %r11 # imm = 0x7FE0000000000000
               	cmpq	%r11, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	leal	(%rax,%rcx), %edx
               	movsd	0x20(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %rcx # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shrq	$0x3f, %rax
               	shll	%eax
               	movl	%edi, %esi
               	subl	%eax, %esi
               	imull	%esi, %ecx
               	addl	%edx, %ecx
               	movsd	0x20(%rsp), %xmm0
               	movq	%xmm0, %rax
               	shrq	$0x3f, %rax
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	addl	%eax, %ecx
               	movsd	0x20(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rdx
               	cmpq	%r11, %rax
               	jbe	<addr>
               	movq	%rdi, %rax
               	cmpl	$0x1, %eax
               	sete	%al
               	movzbq	%al, %rax
               	addl	%ecx, %eax
               	cmpl	$0x2, %eax
               	jne	<addr>
               	movq	$0x7fff, 0x10(%rsp)     # imm = 0x7FFF
               	movzwq	0x10(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	orl	%ecx, %eax
               	shlq	$0x30, %rax
               	orq	$0x1, %rax
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rax, %rdx
               	cmpq	%r11, %rax
               	seta	%dl
               	movzbq	%dl, %rdx
               	movq	$0x7fff, 0x10(%rsp)     # imm = 0x7FFF
               	movzwq	0x10(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	orl	%ecx, %eax
               	shlq	$0x30, %rax
               	orq	$0x1, %rax
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	cmpq	%r11, %rax
               	setb	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movq	$0x7fff, 0x10(%rsp)     # imm = 0x7FFF
               	movzwq	0x10(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	orl	%ecx, %eax
               	shlq	$0x30, %rax
               	orq	$0x1, %rax
               	movabsq	$0x1000000000000, %r11  # imm = 0x1000000000000
               	subq	%r11, %rax
               	movabsq	$0x7ffe000000000000, %r11 # imm = 0x7FFE000000000000
               	cmpq	%r11, %rax
               	setb	%al
               	movzbq	%al, %rax
               	leal	(%rdx,%rax), %ecx
               	movq	$0x7fff, 0x10(%rsp)     # imm = 0x7FFF
               	movzwq	0x10(%rsp), %rax
               	shrq	$0xf, %rax
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	leal	(%rcx,%rax), %edx
               	movabsq	$-0x6000000000000000, %rax # imm = 0xA000000000000000
               	movq	%rax, 0x8(%rsp)
               	movq	$0x7fff, 0x10(%rsp)     # imm = 0x7FFF
               	movzwq	0x10(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	orl	%ecx, %eax
               	shlq	$0x30, %rax
               	orq	$0x1, %rax
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	jbe	<addr>
               	movq	%rdi, %rax
               	cmpl	$0x1, %eax
               	sete	%al
               	movzbq	%al, %rax
               	addl	%edx, %eax
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x68, %rsp
               	retq
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x2, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	movq	%rcx, %rax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x3, %ecx
               	movl	$0x4, %esi
               	movabsq	$0x1000000000000, %r11  # imm = 0x1000000000000
               	cmpq	%r11, %rax
               	movq	%rsi, %rax
               	cmovaeq	%rcx, %rax
               	jmp	<addr>
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rdx
               	cmpq	%r11, %rax
               	jne	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	movq	%rax, %rdx
               	cmpq	%r11, %rax
               	jb	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	movl	$0x4, %edx
               	movl	$0x5, %esi
               	testq	%rax, %rax
               	movq	%rsi, %rax
               	cmovneq	%rdx, %rax
               	jmp	<addr>
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	cmpl	$0x800000, %eax         # imm = 0x800000
               	jb	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	movl	$0x4, %edx
               	movl	$0x5, %esi
               	testl	%eax, %eax
               	movq	%rsi, %rax
               	cmovneq	%rdx, %rax
               	jmp	<addr>
