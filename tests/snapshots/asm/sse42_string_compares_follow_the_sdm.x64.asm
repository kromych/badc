
sse42_string_compares_follow_the_sdm.x64:	file format elf64-x86-64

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

<__badc_str_res>:
               	subq	$0x30, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%rbp
               	pushq	%rbx
               	movslq	%esi, %rsi
               	movslq	%edx, %r13
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x40(%rsp)
               	movl	$0x8, %r15d
               	movl	$0x10, %eax
               	testb	$0x1, %r13b
               	cmoveq	%rax, %r15
               	xorl	%eax, %eax
               	movl	%r13d, %r10d
               	andl	$0x3, %r10d
               	movq	%r13, %rbp
               	sarq	$0x2, %rbp
               	andl	$0x3, %ebp
               	movq	%rax, %rbx
               	jmp	<addr>
               	shlxq	%rax, %rcx, %rcx
               	orl	%ecx, %ebx
               	incq	%rax
               	cmpl	%r15d, %eax
               	jge	<addr>
               	nopw	(%rax,%rax)
               	cmpl	%esi, %eax
               	jge	<addr>
               	cmpl	$0x1, %r10d
               	jl	<addr>
               	cmpl	$0x2, %r10d
               	jl	<addr>
               	nopl	(%rax)
               	cmpl	$0x2, %r10d
               	je	<addr>
               	movswq	0x40(%rsp,%rax,2), %r11
               	xorl	%ecx, %ecx
               	cmpl	$0x1, %ebp
               	jl	<addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x2, %ebp
               	jl	<addr>
               	cmpl	$0x2, %ebp
               	je	<addr>
               	movl	$0x1, %ecx
               	xorl	%r8d, %r8d
               	movl	%r15d, %r11d
               	subl	%eax, %r11d
               	jmp	<addr>
               	incq	%r8
               	cmpl	%r11d, %r8d
               	jge	<addr>
               	cmpl	%edi, %r8d
               	jge	<addr>
               	nopw	(%rax,%rax)
               	testq	%rcx, %rcx
               	je	<addr>
               	leal	(%rax,%r8), %r9d
               	cmpl	%esi, %r9d
               	setl	%dl
               	movzbq	%dl, %rdx
               	xorl	%ecx, %ecx
               	testq	%rdx, %rdx
               	je	<addr>
               	nop
               	cmpl	$0x1, %r10d
               	jl	<addr>
               	cmpl	$0x2, %r10d
               	jl	<addr>
               	cmpl	$0x2, %r10d
               	je	<addr>
               	movswq	0x30(%rsp,%r8,2), %rcx
               	movslq	%r9d, %r9
               	cmpl	$0x1, %r10d
               	jl	<addr>
               	cmpl	$0x2, %r10d
               	jl	<addr>
               	cmpl	$0x2, %r10d
               	je	<addr>
               	movswq	0x40(%rsp,%r9,2), %r9
               	cmpl	%r9d, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	jmp	<addr>
               	movsbq	0x40(%rsp,%r9), %r9
               	jmp	<addr>
               	movswq	0x40(%rsp,%r9,2), %r9
               	andl	$0xffff, %r9d           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	0x40(%rsp,%r9), %r9
               	andl	$0xff, %r9d
               	jmp	<addr>
               	movsbq	0x30(%rsp,%r8), %rcx
               	jmp	<addr>
               	movswq	0x30(%rsp,%r8,2), %rcx
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	%cs:0x30(%rsp,%r8), %rcx
               	andl	$0xff, %ecx
               	jmp	<addr>
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpl	%esi, %eax
               	jge	<addr>
               	cmpl	$0x1, %r10d
               	jl	<addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x2, %r10d
               	jl	<addr>
               	cmpl	$0x2, %r10d
               	je	<addr>
               	movswq	%cs:0x30(%rsp,%rax,2), %rcx
               	cmpl	%r11d, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	jmp	<addr>
               	movsbq	0x30(%rsp,%rax), %rcx
               	jmp	<addr>
               	movswq	0x30(%rsp,%rax,2), %rcx
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	0x30(%rsp,%rax), %rcx
               	andl	$0xff, %ecx
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	cmpl	%esi, %eax
               	setge	%dl
               	movzbq	%dl, %rdx
               	cmpl	%edi, %eax
               	cmovgeq	%rdx, %rcx
               	jmp	<addr>
               	xorl	%r9d, %r9d
               	jmp	<addr>
               	orl	%r8d, %ecx
               	addq	$0x2, %r9
               	leal	0x1(%r9), %r8d
               	cmpl	%edi, %r8d
               	jge	<addr>
               	nopl	(%rax,%rax)
               	cmpl	%esi, %eax
               	jge	<addr>
               	cmpl	$0x1, %r10d
               	jl	<addr>
               	cmpl	$0x2, %r10d
               	jl	<addr>
               	nopl	(%rax)
               	cmpl	$0x2, %r10d
               	je	<addr>
               	movswq	%cs:0x30(%rsp,%r9,2), %r8
               	cmpl	%r11d, %r8d
               	setle	%dl
               	movzbq	%dl, %rdx
               	xorl	%r8d, %r8d
               	testq	%rdx, %rdx
               	je	<addr>
               	leal	0x1(%r9), %edx
               	movslq	%edx, %rdx
               	cmpl	$0x1, %r10d
               	jl	<addr>
               	cmpl	$0x2, %r10d
               	jl	<addr>
               	nopl	(%rax)
               	cmpl	$0x2, %r10d
               	je	<addr>
               	movswq	0x30(%rsp,%rdx,2), %r8
               	cmpl	%r8d, %r11d
               	setle	%r8b
               	movzbq	%r8b, %r8
               	jmp	<addr>
               	movsbq	0x30(%rsp,%rdx), %r8
               	jmp	<addr>
               	movswq	0x30(%rsp,%rdx,2), %r8
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	0x30(%rsp,%rdx), %r8
               	andl	$0xff, %r8d
               	jmp	<addr>
               	movsbq	0x30(%rsp,%r9), %r8
               	jmp	<addr>
               	movswq	0x30(%rsp,%r9,2), %r8
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	0x30(%rsp,%r9), %r8
               	andl	$0xff, %r8d
               	jmp	<addr>
               	xorl	%r9d, %r9d
               	jmp	<addr>
               	cmpl	%r11d, %r8d
               	sete	%r8b
               	movzbq	%r8b, %r8
               	orl	%r8d, %ecx
               	incq	%r9
               	cmpl	%edi, %r9d
               	jge	<addr>
               	cmpl	%esi, %eax
               	jge	<addr>
               	cmpl	$0x1, %r10d
               	jl	<addr>
               	nop
               	cmpl	$0x2, %r10d
               	jl	<addr>
               	cmpl	$0x2, %r10d
               	je	<addr>
               	movswq	0x30(%rsp,%r9,2), %r8
               	jmp	<addr>
               	movsbq	0x30(%rsp,%r9), %r8
               	jmp	<addr>
               	movswq	0x30(%rsp,%r9,2), %r8
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	%cs:0x30(%rsp,%r9), %r8
               	andl	$0xff, %r8d
               	jmp	<addr>
               	movsbq	0x40(%rsp,%rax), %r11
               	jmp	<addr>
               	movswq	%cs:0x40(%rsp,%rax,2), %r11
               	andl	$0xffff, %r11d          # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	0x40(%rsp,%rax), %r11
               	andl	$0xff, %r11d
               	jmp	<addr>
               	xorl	%r11d, %r11d
               	jmp	<addr>
               	movq	%r13, %rax
               	sarq	$0x4, %rax
               	andl	$0x3, %eax
               	cmpl	$0x1, %eax
               	jne	<addr>
               	movl	$0x1, %eax
               	shlxq	%r15, %rax, %rax
               	decl	%eax
               	xorl	%eax, %ebx
               	movq	%rbx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x30, %rsp
               	retq
               	cmpl	$0x3, %eax
               	jne	<addr>
               	movl	$0x1, %eax
               	shlxq	%rsi, %rax, %rax
               	decl	%eax
               	xorl	%eax, %ebx
               	jmp	<addr>

<_mm_cmpistri>:
               	subq	$0x20, %rsp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movups	%xmm0, 0x10(%rsp)
               	movq	%rbx, %r8
               	andq	$0x1, %r8
               	movl	%ebx, %edx
               	andl	$0x3, %edx
               	xorl	%ecx, %ecx
               	movl	$0x8, %eax
               	movl	$0x10, %r9d
               	testq	%r8, %r8
               	cmoveq	%r9, %rax
               	cmpl	%eax, %ecx
               	jge	<addr>
               	cmpl	$0x1, %edx
               	jl	<addr>
               	cmpl	$0x2, %edx
               	jl	<addr>
               	nop
               	cmpl	$0x2, %edx
               	je	<addr>
               	movswq	0x10(%rsp,%rcx,2), %rax
               	testl	%eax, %eax
               	je	<addr>
               	incq	%rcx
               	jmp	<addr>
               	movsbq	0x10(%rsp,%rcx), %rax
               	jmp	<addr>
               	movswq	0x10(%rsp,%rcx,2), %rax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	0x10(%rsp,%rcx), %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movups	%xmm1, 0x10(%rsp)
               	movq	%rbx, %r9
               	andq	$0x1, %r9
               	movl	%ebx, %esi
               	andl	$0x3, %esi
               	xorl	%edx, %edx
               	movl	$0x8, %eax
               	movl	$0x10, %r10d
               	testq	%r9, %r9
               	cmoveq	%r10, %rax
               	cmpl	%eax, %edx
               	jge	<addr>
               	cmpl	$0x1, %esi
               	jl	<addr>
               	cmpl	$0x2, %esi
               	jl	<addr>
               	cmpl	$0x2, %esi
               	je	<addr>
               	movswq	%cs:0x10(%rsp,%rdx,2), %rax
               	testl	%eax, %eax
               	je	<addr>
               	incq	%rdx
               	jmp	<addr>
               	movsbq	0x10(%rsp,%rdx), %rax
               	jmp	<addr>
               	movswq	0x10(%rsp,%rdx,2), %rax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	0x10(%rsp,%rdx), %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movq	%rcx, %rdi
               	movq	%rdx, %rsi
               	movq	%rbx, %rdx
               	callq	<addr>
               	movslq	%eax, %rcx
               	movl	$0x8, %eax
               	movl	$0x10, %edx
               	testb	$0x1, %bl
               	cmoveq	%rdx, %rax
               	testl	%ecx, %ecx
               	jne	<addr>
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	testb	$0x40, %bl
               	je	<addr>
               	decl	%eax
               	movslq	%eax, %rdx
               	sarxq	%rdx, %rcx, %rdx
               	testb	$0x1, %dl
               	jne	<addr>
               	decl	%eax
               	movslq	%eax, %rdx
               	sarxq	%rdx, %rcx, %rdx
               	testb	$0x1, %dl
               	je	<addr>
               	jmp	<addr>
               	xorl	%eax, %eax
               	movslq	%eax, %rdx
               	sarxq	%rdx, %rcx, %rdx
               	testb	$0x1, %dl
               	jne	<addr>
               	incl	%eax
               	movslq	%eax, %rdx
               	sarxq	%rdx, %rcx, %rdx
               	testb	$0x1, %dl
               	je	<addr>
               	jmp	<addr>

<_mm_cmpestri>:
               	pushq	%rbx
               	movslq	%edi, %rdi
               	movq	%rdx, %rbx
               	movslq	%esi, %rsi
               	movq	%rdi, %rax
               	negq	%rax
               	testl	%edi, %edi
               	cmovlq	%rax, %rdi
               	movq	%rbx, %rax
               	andq	$0x1, %rax
               	movl	$0x8, %ecx
               	movl	$0x10, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	cmpq	%rcx, %rdi
               	jle	<addr>
               	movl	$0x8, %edi
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rdi
               	movq	%rsi, %rcx
               	negq	%rcx
               	testl	%esi, %esi
               	cmovlq	%rcx, %rsi
               	movl	$0x8, %ecx
               	movl	$0x10, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	cmpq	%rcx, %rsi
               	jle	<addr>
               	movl	$0x8, %esi
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rsi
               	movq	%rbx, %rdx
               	callq	<addr>
               	movslq	%eax, %rcx
               	movl	$0x8, %eax
               	movl	$0x10, %edx
               	testb	$0x1, %bl
               	cmoveq	%rdx, %rax
               	testl	%ecx, %ecx
               	jne	<addr>
               	popq	%rbx
               	retq
               	testb	$0x40, %bl
               	je	<addr>
               	decl	%eax
               	movslq	%eax, %rdx
               	sarxq	%rdx, %rcx, %rdx
               	testb	$0x1, %dl
               	jne	<addr>
               	decl	%eax
               	movslq	%eax, %rdx
               	sarxq	%rdx, %rcx, %rdx
               	testb	$0x1, %dl
               	je	<addr>
               	jmp	<addr>
               	xorl	%eax, %eax
               	movslq	%eax, %rdx
               	sarxq	%rdx, %rcx, %rdx
               	testb	$0x1, %dl
               	jne	<addr>
               	incl	%eax
               	movslq	%eax, %rdx
               	sarxq	%rdx, %rcx, %rdx
               	testb	$0x1, %dl
               	je	<addr>
               	jmp	<addr>

<_mm_cmpistra>:
               	subq	$0x18, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbp
               	movups	%xmm0, 0x10(%rsp)
               	movq	%rbp, %r8
               	andq	$0x1, %r8
               	movl	%ebp, %edx
               	andl	$0x3, %edx
               	xorl	%ecx, %ecx
               	movl	$0x8, %eax
               	movl	$0x10, %r9d
               	testq	%r8, %r8
               	cmoveq	%r9, %rax
               	cmpl	%eax, %ecx
               	jge	<addr>
               	cmpl	$0x1, %edx
               	jl	<addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x2, %edx
               	jl	<addr>
               	cmpl	$0x2, %edx
               	je	<addr>
               	movswq	0x10(%rsp,%rcx,2), %rax
               	testl	%eax, %eax
               	je	<addr>
               	incq	%rcx
               	jmp	<addr>
               	movsbq	%cs:0x10(%rsp,%rcx), %rax
               	jmp	<addr>
               	movswq	0x10(%rsp,%rcx,2), %rax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	0x10(%rsp,%rcx), %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movups	%xmm1, 0x10(%rsp)
               	movq	%rbp, %r8
               	andq	$0x1, %r8
               	movl	%ebp, %edx
               	andl	$0x3, %edx
               	xorl	%ebx, %ebx
               	movl	$0x8, %eax
               	movl	$0x10, %r9d
               	testq	%r8, %r8
               	cmoveq	%r9, %rax
               	cmpl	%eax, %ebx
               	jge	<addr>
               	cmpl	$0x1, %edx
               	jl	<addr>
               	cmpl	$0x2, %edx
               	jl	<addr>
               	cmpl	$0x2, %edx
               	je	<addr>
               	movswq	0x10(%rsp,%rbx,2), %rax
               	testl	%eax, %eax
               	je	<addr>
               	incq	%rbx
               	jmp	<addr>
               	movsbq	0x10(%rsp,%rbx), %rax
               	jmp	<addr>
               	movswq	0x10(%rsp,%rbx,2), %rax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	0x10(%rsp,%rbx), %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movq	%rcx, %rdi
               	movq	%rbp, %rdx
               	movq	%rbx, %rsi
               	callq	<addr>
               	movl	$0x8, %ecx
               	movl	$0x10, %edx
               	testb	$0x1, %bpl
               	cmoveq	%rdx, %rcx
               	xorl	%edx, %edx
               	cmpl	%ecx, %ebx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%eax, %eax
               	cmovneq	%rdx, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x18, %rsp
               	retq

<_mm_cmpestra>:
               	pushq	%rax
               	pushq	%rbp
               	pushq	%rbx
               	movslq	%edi, %rdi
               	movq	%rdx, %rbp
               	movslq	%esi, %rsi
               	movq	%rdi, %rax
               	negq	%rax
               	testl	%edi, %edi
               	cmovlq	%rax, %rdi
               	movq	%rbp, %rax
               	andq	$0x1, %rax
               	movl	$0x8, %ecx
               	movl	$0x10, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	cmpq	%rcx, %rdi
               	jle	<addr>
               	movl	$0x8, %edi
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rdi
               	movq	%rsi, %rbx
               	negq	%rbx
               	testl	%esi, %esi
               	cmovgeq	%rsi, %rbx
               	movl	$0x8, %ecx
               	movl	$0x10, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	cmpq	%rcx, %rbx
               	jle	<addr>
               	movl	$0x8, %ebx
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rbx
               	movq	%rbx, %rsi
               	movq	%rbp, %rdx
               	callq	<addr>
               	movl	$0x8, %ecx
               	movl	$0x10, %edx
               	testb	$0x1, %bpl
               	cmoveq	%rdx, %rcx
               	xorl	%edx, %edx
               	cmpl	%ecx, %ebx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%eax, %eax
               	cmovneq	%rdx, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq

<_mm_cmpistrc>:
               	subq	$0x18, %rsp
               	movups	%xmm0, (%rsp)
               	movq	%rdi, %r8
               	andq	$0x1, %r8
               	movl	%edi, %edx
               	andl	$0x3, %edx
               	xorl	%ecx, %ecx
               	movl	$0x8, %eax
               	movl	$0x10, %r9d
               	testq	%r8, %r8
               	cmoveq	%r9, %rax
               	cmpl	%eax, %ecx
               	jge	<addr>
               	cmpl	$0x1, %edx
               	jl	<addr>
               	cmpl	$0x2, %edx
               	jl	<addr>
               	cmpl	$0x2, %edx
               	je	<addr>
               	movswq	(%rsp,%rcx,2), %rax
               	testl	%eax, %eax
               	je	<addr>
               	incq	%rcx
               	jmp	<addr>
               	movsbq	(%rsp,%rcx), %rax
               	jmp	<addr>
               	movswq	(%rsp,%rcx,2), %rax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	(%rsp,%rcx), %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movups	%xmm1, (%rsp)
               	movq	%rdi, %r9
               	andq	$0x1, %r9
               	movl	%edi, %esi
               	andl	$0x3, %esi
               	xorl	%edx, %edx
               	movl	$0x8, %eax
               	movl	$0x10, %r10d
               	testq	%r9, %r9
               	cmoveq	%r10, %rax
               	cmpl	%eax, %edx
               	jge	<addr>
               	cmpl	$0x1, %esi
               	jl	<addr>
               	cmpl	$0x2, %esi
               	jl	<addr>
               	nopl	(%rax)
               	cmpl	$0x2, %esi
               	je	<addr>
               	movswq	(%rsp,%rdx,2), %rax
               	testl	%eax, %eax
               	je	<addr>
               	incq	%rdx
               	jmp	<addr>
               	movsbq	(%rsp,%rdx), %rax
               	jmp	<addr>
               	movswq	(%rsp,%rdx,2), %rax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	(%rsp,%rdx), %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movq	%rdx, %rsi
               	movq	%rdi, %rdx
               	movq	%rcx, %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	addq	$0x18, %rsp
               	retq

<_mm_cmpestrc>:
               	pushq	%rax
               	movslq	%edi, %rdi
               	movslq	%esi, %rsi
               	movq	%rdi, %rax
               	negq	%rax
               	testl	%edi, %edi
               	cmovlq	%rax, %rdi
               	movq	%rdx, %rax
               	andq	$0x1, %rax
               	movl	$0x8, %ecx
               	movl	$0x10, %r8d
               	testq	%rax, %rax
               	cmoveq	%r8, %rcx
               	cmpq	%rcx, %rdi
               	jle	<addr>
               	movl	$0x8, %edi
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rdi
               	movq	%rsi, %rcx
               	negq	%rcx
               	testl	%esi, %esi
               	cmovlq	%rcx, %rsi
               	movl	$0x8, %ecx
               	movl	$0x10, %r8d
               	testq	%rax, %rax
               	cmoveq	%r8, %rcx
               	cmpq	%rcx, %rsi
               	jle	<addr>
               	movl	$0x8, %esi
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rsi
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	popq	%r11
               	retq

<_mm_cmpistro>:
               	subq	$0x18, %rsp
               	movups	%xmm0, (%rsp)
               	movq	%rdi, %r8
               	andq	$0x1, %r8
               	movl	%edi, %edx
               	andl	$0x3, %edx
               	xorl	%ecx, %ecx
               	movl	$0x8, %eax
               	movl	$0x10, %r9d
               	testq	%r8, %r8
               	cmoveq	%r9, %rax
               	cmpl	%eax, %ecx
               	jge	<addr>
               	cmpl	$0x1, %edx
               	jl	<addr>
               	cmpl	$0x2, %edx
               	jl	<addr>
               	cmpl	$0x2, %edx
               	je	<addr>
               	movswq	(%rsp,%rcx,2), %rax
               	testl	%eax, %eax
               	je	<addr>
               	incq	%rcx
               	jmp	<addr>
               	movsbq	(%rsp,%rcx), %rax
               	jmp	<addr>
               	movswq	(%rsp,%rcx,2), %rax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	(%rsp,%rcx), %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movups	%xmm1, (%rsp)
               	movq	%rdi, %r9
               	andq	$0x1, %r9
               	movl	%edi, %esi
               	andl	$0x3, %esi
               	xorl	%edx, %edx
               	movl	$0x8, %eax
               	movl	$0x10, %r10d
               	testq	%r9, %r9
               	cmoveq	%r10, %rax
               	cmpl	%eax, %edx
               	jge	<addr>
               	cmpl	$0x1, %esi
               	jl	<addr>
               	cmpl	$0x2, %esi
               	jl	<addr>
               	nopl	(%rax)
               	cmpl	$0x2, %esi
               	je	<addr>
               	movswq	(%rsp,%rdx,2), %rax
               	testl	%eax, %eax
               	je	<addr>
               	incq	%rdx
               	jmp	<addr>
               	movsbq	(%rsp,%rdx), %rax
               	jmp	<addr>
               	movswq	(%rsp,%rdx,2), %rax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	(%rsp,%rdx), %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movq	%rdx, %rsi
               	movq	%rdi, %rdx
               	movq	%rcx, %rdi
               	callq	<addr>
               	andl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq

<_mm_cmpestro>:
               	pushq	%rax
               	movslq	%edi, %rdi
               	movslq	%esi, %rsi
               	movq	%rdi, %rax
               	negq	%rax
               	testl	%edi, %edi
               	cmovlq	%rax, %rdi
               	movq	%rdx, %rax
               	andq	$0x1, %rax
               	movl	$0x8, %ecx
               	movl	$0x10, %r8d
               	testq	%rax, %rax
               	cmoveq	%r8, %rcx
               	cmpq	%rcx, %rdi
               	jle	<addr>
               	movl	$0x8, %edi
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rdi
               	movq	%rsi, %rcx
               	negq	%rcx
               	testl	%esi, %esi
               	cmovlq	%rcx, %rsi
               	movl	$0x8, %ecx
               	movl	$0x10, %r8d
               	testq	%rax, %rax
               	cmoveq	%r8, %rcx
               	cmpq	%rcx, %rsi
               	jle	<addr>
               	movl	$0x8, %esi
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rsi
               	callq	<addr>
               	andl	$0x1, %eax
               	popq	%r11
               	retq

<_mm_cmpistrs>:
               	subq	$0x18, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbp
               	movups	%xmm0, 0x10(%rsp)
               	movq	%rbp, %rsi
               	andq	$0x1, %rsi
               	movl	%ebp, %ecx
               	andl	$0x3, %ecx
               	xorl	%ebx, %ebx
               	movl	$0x8, %eax
               	movl	$0x10, %r8d
               	testq	%rsi, %rsi
               	cmoveq	%r8, %rax
               	cmpl	%eax, %ebx
               	jge	<addr>
               	cmpl	$0x1, %ecx
               	jl	<addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x2, %ecx
               	jl	<addr>
               	cmpl	$0x2, %ecx
               	je	<addr>
               	movswq	0x10(%rsp,%rbx,2), %rax
               	testl	%eax, %eax
               	je	<addr>
               	incq	%rbx
               	jmp	<addr>
               	movsbq	%cs:0x10(%rsp,%rbx), %rax
               	jmp	<addr>
               	movswq	0x10(%rsp,%rbx,2), %rax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	0x10(%rsp,%rbx), %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movups	%xmm1, 0x10(%rsp)
               	movq	%rbp, %r8
               	andq	$0x1, %r8
               	movl	%ebp, %edx
               	andl	$0x3, %edx
               	xorl	%ecx, %ecx
               	movl	$0x8, %eax
               	movl	$0x10, %r9d
               	testq	%r8, %r8
               	cmoveq	%r9, %rax
               	cmpl	%eax, %ecx
               	jge	<addr>
               	cmpl	$0x1, %edx
               	jl	<addr>
               	cmpl	$0x2, %edx
               	jl	<addr>
               	cmpl	$0x2, %edx
               	je	<addr>
               	movswq	0x10(%rsp,%rcx,2), %rax
               	testl	%eax, %eax
               	je	<addr>
               	incq	%rcx
               	jmp	<addr>
               	movsbq	0x10(%rsp,%rcx), %rax
               	jmp	<addr>
               	movswq	0x10(%rsp,%rcx,2), %rax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	0x10(%rsp,%rcx), %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movq	%rbx, %rdi
               	movq	%rbp, %rdx
               	movq	%rcx, %rsi
               	callq	<addr>
               	movl	$0x8, %eax
               	movl	$0x10, %ecx
               	testb	$0x1, %bpl
               	cmoveq	%rcx, %rax
               	cmpl	%eax, %ebx
               	setl	%al
               	movzbq	%al, %rax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x18, %rsp
               	retq

<_mm_cmpestrs>:
               	pushq	%rax
               	pushq	%rbp
               	pushq	%rbx
               	movslq	%edi, %rdi
               	movq	%rdx, %rbp
               	movslq	%esi, %rsi
               	movq	%rdi, %rbx
               	negq	%rbx
               	testl	%edi, %edi
               	cmovgeq	%rdi, %rbx
               	movq	%rbp, %rax
               	andq	$0x1, %rax
               	movl	$0x8, %ecx
               	movl	$0x10, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	cmpq	%rcx, %rbx
               	jle	<addr>
               	movl	$0x8, %ebx
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rbx
               	movq	%rsi, %rcx
               	negq	%rcx
               	testl	%esi, %esi
               	cmovlq	%rcx, %rsi
               	movl	$0x8, %ecx
               	movl	$0x10, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	cmpq	%rcx, %rsi
               	jle	<addr>
               	movl	$0x8, %esi
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rsi
               	movq	%rbx, %rdi
               	movq	%rbp, %rdx
               	callq	<addr>
               	movl	$0x8, %eax
               	movl	$0x10, %ecx
               	testb	$0x1, %bpl
               	cmoveq	%rcx, %rax
               	cmpl	%eax, %ebx
               	setl	%al
               	movzbq	%al, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq

<_mm_cmpistrz>:
               	subq	$0x18, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbp
               	movups	%xmm0, 0x10(%rsp)
               	movq	%rbp, %r8
               	andq	$0x1, %r8
               	movl	%ebp, %edx
               	andl	$0x3, %edx
               	xorl	%ecx, %ecx
               	movl	$0x8, %eax
               	movl	$0x10, %r9d
               	testq	%r8, %r8
               	cmoveq	%r9, %rax
               	cmpl	%eax, %ecx
               	jge	<addr>
               	cmpl	$0x1, %edx
               	jl	<addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x2, %edx
               	jl	<addr>
               	cmpl	$0x2, %edx
               	je	<addr>
               	movswq	0x10(%rsp,%rcx,2), %rax
               	testl	%eax, %eax
               	je	<addr>
               	incq	%rcx
               	jmp	<addr>
               	movsbq	%cs:0x10(%rsp,%rcx), %rax
               	jmp	<addr>
               	movswq	0x10(%rsp,%rcx,2), %rax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	0x10(%rsp,%rcx), %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movups	%xmm1, 0x10(%rsp)
               	movq	%rbp, %r8
               	andq	$0x1, %r8
               	movl	%ebp, %edx
               	andl	$0x3, %edx
               	xorl	%ebx, %ebx
               	movl	$0x8, %eax
               	movl	$0x10, %r9d
               	testq	%r8, %r8
               	cmoveq	%r9, %rax
               	cmpl	%eax, %ebx
               	jge	<addr>
               	cmpl	$0x1, %edx
               	jl	<addr>
               	cmpl	$0x2, %edx
               	jl	<addr>
               	cmpl	$0x2, %edx
               	je	<addr>
               	movswq	0x10(%rsp,%rbx,2), %rax
               	testl	%eax, %eax
               	je	<addr>
               	incq	%rbx
               	jmp	<addr>
               	movsbq	0x10(%rsp,%rbx), %rax
               	jmp	<addr>
               	movswq	0x10(%rsp,%rbx,2), %rax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	0x10(%rsp,%rbx), %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movq	%rcx, %rdi
               	movq	%rbp, %rdx
               	movq	%rbx, %rsi
               	callq	<addr>
               	movl	$0x8, %eax
               	movl	$0x10, %ecx
               	testb	$0x1, %bpl
               	cmoveq	%rcx, %rax
               	cmpl	%eax, %ebx
               	setl	%al
               	movzbq	%al, %rax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x18, %rsp
               	retq

<_mm_cmpestrz>:
               	pushq	%rax
               	pushq	%rbp
               	pushq	%rbx
               	movslq	%edi, %rdi
               	movq	%rdx, %rbp
               	movslq	%esi, %rsi
               	movq	%rdi, %rax
               	negq	%rax
               	testl	%edi, %edi
               	cmovlq	%rax, %rdi
               	movq	%rbp, %rax
               	andq	$0x1, %rax
               	movl	$0x8, %ecx
               	movl	$0x10, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	cmpq	%rcx, %rdi
               	jle	<addr>
               	movl	$0x8, %edi
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rdi
               	movq	%rsi, %rbx
               	negq	%rbx
               	testl	%esi, %esi
               	cmovgeq	%rsi, %rbx
               	movl	$0x8, %ecx
               	movl	$0x10, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	cmpq	%rcx, %rbx
               	jle	<addr>
               	movl	$0x8, %ebx
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rbx
               	movq	%rbx, %rsi
               	movq	%rbp, %rdx
               	callq	<addr>
               	movl	$0x8, %eax
               	movl	$0x10, %ecx
               	testb	$0x1, %bpl
               	cmoveq	%rcx, %rax
               	cmpl	%eax, %ebx
               	setl	%al
               	movzbq	%al, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq

<_mm_cmpistrm>:
               	subq	$0x40, %rsp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movups	%xmm0, 0x10(%rsp)
               	movq	%rbx, %r8
               	andq	$0x1, %r8
               	movl	%ebx, %edx
               	andl	$0x3, %edx
               	xorl	%ecx, %ecx
               	movl	$0x8, %eax
               	movl	$0x10, %r9d
               	testq	%r8, %r8
               	cmoveq	%r9, %rax
               	cmpl	%eax, %ecx
               	jge	<addr>
               	cmpl	$0x1, %edx
               	jl	<addr>
               	cmpl	$0x2, %edx
               	jl	<addr>
               	nop
               	cmpl	$0x2, %edx
               	je	<addr>
               	movswq	0x10(%rsp,%rcx,2), %rax
               	testl	%eax, %eax
               	je	<addr>
               	incq	%rcx
               	jmp	<addr>
               	movsbq	0x10(%rsp,%rcx), %rax
               	jmp	<addr>
               	movswq	0x10(%rsp,%rcx,2), %rax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	0x10(%rsp,%rcx), %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movups	%xmm1, 0x10(%rsp)
               	movq	%rbx, %r9
               	andq	$0x1, %r9
               	movl	%ebx, %esi
               	andl	$0x3, %esi
               	xorl	%edx, %edx
               	movl	$0x8, %eax
               	movl	$0x10, %r10d
               	testq	%r9, %r9
               	cmoveq	%r10, %rax
               	cmpl	%eax, %edx
               	jge	<addr>
               	cmpl	$0x1, %esi
               	jl	<addr>
               	cmpl	$0x2, %esi
               	jl	<addr>
               	cmpl	$0x2, %esi
               	je	<addr>
               	movswq	%cs:0x10(%rsp,%rdx,2), %rax
               	testl	%eax, %eax
               	je	<addr>
               	incq	%rdx
               	jmp	<addr>
               	movsbq	0x10(%rsp,%rdx), %rax
               	jmp	<addr>
               	movswq	0x10(%rsp,%rdx,2), %rax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	jmp	<addr>
               	movsbq	0x10(%rsp,%rdx), %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movq	%rcx, %rdi
               	movq	%rdx, %rsi
               	movq	%rbx, %rdx
               	callq	<addr>
               	movslq	%eax, %rcx
               	testb	$0x40, %bl
               	jne	<addr>
               	leaq	0x10(%rsp), %rcx
               	movl	%eax, %eax
               	movq	%rax, 0x10(%rsp)
               	movq	$0x0, 0x18(%rsp)
               	movups	(%rcx), %xmm0
               	popq	%rbx
               	addq	$0x40, %rsp
               	retq
               	xorl	%edx, %edx
               	movq	%rdx, %rax
               	sarxq	%rax, %rcx, %rsi
               	movq	$-0x1, %r8
               	testb	$0x1, %sil
               	cmoveq	%rdx, %r8
               	movb	%r8b, 0x20(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%edx, %edx
               	movq	%rdx, %rax
               	sarxq	%rax, %rcx, %rsi
               	movq	$-0x1, %r8
               	testb	$0x1, %sil
               	cmoveq	%rdx, %r8
               	movw	%r8w, 0x30(%rsp,%rax,2)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	testb	$0x1, %bl
               	je	<addr>
               	leaq	0x30(%rsp), %rcx
               	jmp	<addr>
               	leaq	0x20(%rsp), %rcx
               	jmp	<addr>

<_mm_cmpestrm>:
               	subq	$0x40, %rsp
               	pushq	%rbx
               	movslq	%edi, %rdi
               	movq	%rdx, %rbx
               	movslq	%esi, %rsi
               	movq	%rdi, %rax
               	negq	%rax
               	testl	%edi, %edi
               	cmovlq	%rax, %rdi
               	movq	%rbx, %rax
               	andq	$0x1, %rax
               	movl	$0x8, %ecx
               	movl	$0x10, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	cmpq	%rcx, %rdi
               	jle	<addr>
               	movl	$0x8, %edi
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rdi
               	movq	%rsi, %rcx
               	negq	%rcx
               	testl	%esi, %esi
               	cmovlq	%rcx, %rsi
               	movl	$0x8, %ecx
               	movl	$0x10, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	cmpq	%rcx, %rsi
               	jle	<addr>
               	movl	$0x8, %esi
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rsi
               	movq	%rbx, %rdx
               	callq	<addr>
               	movslq	%eax, %rcx
               	testb	$0x40, %bl
               	jne	<addr>
               	leaq	0x30(%rsp), %rcx
               	movl	%eax, %eax
               	movq	%rax, 0x30(%rsp)
               	movq	$0x0, 0x38(%rsp)
               	movups	(%rcx), %xmm0
               	popq	%rbx
               	addq	$0x40, %rsp
               	retq
               	xorl	%esi, %esi
               	movq	%rsi, %rax
               	sarxq	%rax, %rcx, %rdi
               	movq	$-0x1, %r9
               	testb	$0x1, %dil
               	cmoveq	%rsi, %r9
               	movb	%r9b, 0x10(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%esi, %esi
               	movq	%rsi, %rax
               	sarxq	%rax, %rcx, %rdi
               	movq	$-0x1, %r9
               	testb	$0x1, %dil
               	cmoveq	%rsi, %r9
               	movw	%r9w, 0x20(%rsp,%rax,2)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	testb	$0x1, %bl
               	je	<addr>
               	leaq	0x20(%rsp), %rcx
               	jmp	<addr>
               	leaq	0x10(%rsp), %rcx
               	jmp	<addr>

<model>:
               	subq	$0x438, %rsp            # imm = 0x438
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %r13
               	movslq	%r9d, %r9
               	movq	%r8, %r14
               	movq	%rcx, %rbp
               	movq	%rdx, %r15
               	movl	$0x8, %ebx
               	movl	$0x10, %eax
               	testb	$0x1, %r9b
               	movq	%r9, 0x48(%rsp)
               	cmoveq	%rax, %rbx
               	movq	0x48(%rsp), %rax
               	movq	%rax, %rdx
               	sarq	$0x2, %rdx
               	andl	$0x3, %edx
               	xorl	%ecx, %ecx
               	andl	$0x3, %eax
               	cmpl	%ebx, %ecx
               	jge	<addr>
               	xorl	%edi, %edi
               	movl	%ecx, %r8d
               	shll	%r8d
               	movslq	%r8d, %r8
               	leal	0x1(%r8), %r9d
               	movslq	%r9d, %r10
               	movq	%r10, 0x58(%rsp)
               	movq	%rcx, %r12
               	shlq	$0x6, %r12
               	movq	%r8, 0x50(%rsp)
               	movq	%r13, 0x40(%rsp)
               	jmp	<addr>
               	incq	%rdi
               	cmpl	%ebx, %edi
               	jge	<addr>
               	cmpl	%r15d, %ecx
               	setl	%r8b
               	movzbq	%r8b, %r8
               	cmpl	%r14d, %edi
               	setl	%r13b
               	movzbq	%r13b, %r13
               	cmpl	$0x1, %eax
               	jl	<addr>
               	cmpl	$0x2, %eax
               	jl	<addr>
               	cmpl	$0x2, %eax
               	je	<addr>
               	movq	%rax, 0x38(%rsp)
               	movq	0x50(%rsp), %r10
               	movzbq	(%rsi,%r10), %rax
               	movq	0x58(%rsp), %r10
               	movzbq	(%rsi,%r10), %r9
               	shll	$0x8, %r9d
               	orl	%r9d, %eax
               	movswq	%ax, %r9
               	movq	0x38(%rsp), %rax
               	cmpl	$0x1, %eax
               	jl	<addr>
               	cmpl	$0x2, %eax
               	jl	<addr>
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	%edi, %r10d
               	shll	%r10d
               	movslq	%r10d, %r10
               	movzbq	(%rbp,%r10), %r11
               	incl	%r10d
               	movslq	%r10d, %r10
               	movzbq	(%rbp,%r10), %r10
               	shll	$0x8, %r10d
               	orl	%r10d, %r11d
               	movswq	%r11w, %r10
               	cmpl	$0x1, %edx
               	jne	<addr>
               	cmpl	%r9d, %r10d
               	setle	%r11b
               	movzbq	%r11b, %r11
               	cmpl	%r9d, %r10d
               	setge	%r9b
               	movzbq	%r9b, %r9
               	testb	$0x1, %cl
               	cmovneq	%r11, %r9
               	testq	%r8, %r8
               	je	<addr>
               	testq	%r13, %r13
               	je	<addr>
               	leaq	0x60(%rsp), %r8
               	addq	%r12, %r8
               	movl	%r9d, (%r8,%rdi,4)
               	jmp	<addr>
               	testl	%edx, %edx
               	je	<addr>
               	cmpl	$0x1, %edx
               	jne	<addr>
               	leaq	%cs:0x60(%rsp), %r8
               	addq	%r12, %r8
               	movl	$0x0, (%r8,%rdi,4)
               	jmp	<addr>
               	cmpl	$0x2, %edx
               	jne	<addr>
               	leaq	0x60(%rsp), %r9
               	addq	%r12, %r9
               	xorl	%r10d, %r10d
               	testl	%r13d, %r13d
               	sete	%r11b
               	movzbq	%r11b, %r11
               	testl	%r8d, %r8d
               	cmoveq	%r11, %r10
               	movl	%r10d, (%r9,%rdi,4)
               	jmp	<addr>
               	leaq	0x60(%rsp), %r9
               	addq	%r12, %r9
               	testl	%r8d, %r8d
               	sete	%r8b
               	movzbq	%r8b, %r8
               	movl	%r8d, (%r9,%rdi,4)
               	jmp	<addr>
               	cmpl	%r10d, %r9d
               	sete	%r9b
               	movzbq	%r9b, %r9
               	jmp	<addr>
               	movzbq	(%rbp,%rdi), %r10
               	movsbq	%r10b, %r10
               	jmp	<addr>
               	movl	%edi, %r10d
               	shll	%r10d
               	movslq	%r10d, %r11
               	movzbq	(%rbp,%r11), %r10
               	incl	%r11d
               	movslq	%r11d, %r11
               	movzbq	(%rbp,%r11), %r11
               	shll	$0x8, %r11d
               	orl	%r11d, %r10d
               	jmp	<addr>
               	movzbq	(%rbp,%rdi), %r10
               	jmp	<addr>
               	movzbq	(%rsi,%rcx), %r9
               	movsbq	%r9b, %r9
               	jmp	<addr>
               	movq	0x50(%rsp), %r10
               	movzbq	(%rsi,%r10), %r9
               	movq	0x58(%rsp), %r11
               	movzbq	(%rsi,%r11), %r10
               	shll	$0x8, %r10d
               	orl	%r10d, %r9d
               	jmp	<addr>
               	movzbq	(%rsi,%rcx), %r9
               	jmp	<addr>
               	movq	%cs:0x40(%rsp), %r13
               	incq	%rcx
               	cmpl	%ebx, %ecx
               	jl	<addr>
               	xorl	%edi, %edi
               	movq	%rdi, %r8
               	jmp	<addr>
               	shlxq	%rdi, %rcx, %rax
               	orl	%eax, %r8d
               	incq	%rdi
               	cmpl	%ebx, %edi
               	jge	<addr>
               	xorl	%ecx, %ecx
               	testl	%edx, %edx
               	jne	<addr>
               	xorl	%esi, %esi
               	cmpl	%ebx, %esi
               	jge	<addr>
               	leaq	0x60(%rsp), %rax
               	movq	%rsi, %r9
               	shlq	$0x6, %r9
               	addq	%r9, %rax
               	orl	(%rax,%rdi,4), %ecx
               	incq	%rsi
               	cmpl	%ebx, %esi
               	jl	<addr>
               	jmp	<addr>
               	cmpl	$0x1, %edx
               	jne	<addr>
               	xorl	%esi, %esi
               	jmp	<addr>
               	orl	%r9d, %ecx
               	addq	$0x2, %rsi
               	cmpl	%ebx, %esi
               	jge	<addr>
               	leaq	%cs:0x60(%rsp), %rax
               	movq	%rsi, %r9
               	shlq	$0x6, %r9
               	addq	%r9, %rax
               	movslq	(%rax,%rdi,4), %rax
               	xorl	%r9d, %r9d
               	testq	%rax, %rax
               	je	<addr>
               	leaq	0x60(%rsp), %r9
               	leaq	0x1(%rsi), %rax
               	shlq	$0x6, %rax
               	addq	%r9, %rax
               	cmpl	$0x0, (%rax,%rdi,4)
               	setne	%r9b
               	movzbq	%r9b, %r9
               	jmp	<addr>
               	cmpl	$0x2, %edx
               	jne	<addr>
               	leaq	0x60(%rsp), %rax
               	movq	%rdi, %rcx
               	shlq	$0x6, %rcx
               	addq	%rcx, %rax
               	movl	(%rax,%rdi,4), %ecx
               	jmp	<addr>
               	movl	$0x1, %ecx
               	xorl	%eax, %eax
               	movl	%ebx, %r9d
               	subl	%edi, %r9d
               	movq	%rdi, %rsi
               	cmpl	%r9d, %eax
               	jge	<addr>
               	leaq	0x60(%rsp), %r10
               	movq	%rax, %r11
               	shlq	$0x6, %r11
               	addq	%r11, %r10
               	andl	(%r10,%rsi,4), %ecx
               	incq	%rax
               	incq	%rsi
               	cmpl	%r9d, %eax
               	jl	<addr>
               	jmp	<addr>
               	movq	0x48(%rsp), %rcx
               	sarq	$0x4, %rcx
               	andl	$0x3, %ecx
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%ebx, %eax
               	jge	<addr>
               	cmpl	$0x1, %ecx
               	je	<addr>
               	cmpl	$0x3, %ecx
               	jne	<addr>
               	nopl	(%rax)
               	cmpl	%r14d, %eax
               	jge	<addr>
               	movl	$0x1, %edx
               	shlxq	%rax, %rdx, %rdx
               	xorl	%edx, %r8d
               	jmp	<addr>
               	xorl	%eax, %eax
               	movq	$0x0, 0x8(%r13)
               	movq	$0x0, 0x10(%r13)
               	movq	$0x0, 0x18(%r13)
               	movq	$0x0, 0x20(%r13)
               	movl	%r8d, (%r13)
               	movl	%ebx, 0x4(%r13)
               	movslq	%r8d, %rdx
               	movq	0x48(%rsp), %rsi
               	andq	$0x40, %rsi
               	jmp	<addr>
               	incq	%rax
               	cmpl	%ebx, %eax
               	jge	<addr>
               	sarxq	%rax, %rdx, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	nopl	(%rax)
               	testq	%rsi, %rsi
               	jne	<addr>
               	cmpl	%ebx, 0x4(%r13)
               	jne	<addr>
               	movl	%eax, 0x4(%r13)
               	jmp	<addr>
               	movq	0x48(%rsp), %rax
               	testb	$0x40, %al
               	je	<addr>
               	xorl	%edi, %edi
               	movslq	%r8d, %r10
               	cmpl	%ebx, %edi
               	jge	<addr>
               	xorl	%ecx, %ecx
               	sarxq	%rdi, %r10, %r9
               	andq	$0x1, %r9
               	movl	$0x10, %eax
               	cltd
               	idivl	%ebx
               	movq	%rax, %rsi
               	cmpl	%esi, %ecx
               	jge	<addr>
               	imull	%edi, %esi
               	leal	(%rsi,%rcx), %eax
               	movslq	%eax, %rax
               	movl	$0xff, %edx
               	xorl	%esi, %esi
               	testq	%r9, %r9
               	cmoveq	%rsi, %rdx
               	movb	%dl, 0x8(%r13,%rax)
               	incl	%ecx
               	movl	$0x10, %eax
               	cltd
               	idivl	%ebx
               	movq	%rax, %rsi
               	cmpl	%esi, %ecx
               	jl	<addr>
               	incq	%rdi
               	cmpl	%ebx, %edi
               	jl	<addr>
               	testl	%r8d, %r8d
               	setne	%al
               	movzbq	%al, %rax
               	movl	%eax, 0x18(%r13)
               	cmpl	%ebx, %r14d
               	setl	%al
               	movzbq	%al, %rax
               	movl	%eax, 0x1c(%r13)
               	cmpl	%ebx, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	movl	%eax, 0x20(%r13)
               	movl	%r8d, %eax
               	andl	$0x1, %eax
               	movl	%eax, 0x24(%r13)
               	movq	%r13, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x438, %rsp            # imm = 0x438
               	retq
               	movb	%r8b, 0x8(%r13)
               	movslq	%r8d, %rax
               	sarq	$0x8, %rax
               	movb	%al, 0x9(%r13)
               	jmp	<addr>

<implicit_length>:
               	movl	$0x8, %edx
               	movl	$0x10, %eax
               	testb	$0x1, %sil
               	cmoveq	%rax, %rdx
               	xorl	%eax, %eax
               	andl	$0x3, %esi
               	cmpl	%edx, %eax
               	jge	<addr>
               	nop
               	cmpl	$0x1, %esi
               	jl	<addr>
               	cmpl	$0x2, %esi
               	jl	<addr>
               	cmpl	$0x2, %esi
               	je	<addr>
               	movl	%eax, %ecx
               	shll	%ecx
               	movslq	%ecx, %rcx
               	movzbq	(%rdi,%rcx), %r8
               	incl	%ecx
               	movslq	%ecx, %rcx
               	movzbq	(%rdi,%rcx), %rcx
               	shll	$0x8, %ecx
               	orl	%ecx, %r8d
               	movswq	%r8w, %rcx
               	testl	%ecx, %ecx
               	je	<addr>
               	jmp	<addr>
               	movzbq	(%rdi,%rax), %rcx
               	movsbq	%cl, %rcx
               	jmp	<addr>
               	movl	%eax, %ecx
               	shll	%ecx
               	movslq	%ecx, %r8
               	movzbq	(%rdi,%r8), %rcx
               	incl	%r8d
               	movslq	%r8d, %r8
               	movzbq	(%rdi,%r8), %r8
               	shll	$0x8, %r8d
               	orl	%r8d, %ecx
               	jmp	<addr>
               	movzbq	(%rdi,%rax), %rcx
               	testl	%ecx, %ecx
               	je	<addr>
               	incq	%rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	retq

<explicit_length>:
               	movslq	%edi, %rdi
               	movl	$0x8, %eax
               	movl	$0x10, %ecx
               	testb	$0x1, %sil
               	cmoveq	%rcx, %rax
               	movq	%rdi, %rcx
               	negq	%rcx
               	testl	%edi, %edi
               	cmovlq	%rcx, %rdi
               	cmpq	%rax, %rdi
               	cmovleq	%rdi, %rax
               	retq

<compare>:
               	subq	$0x48, %rsp
               	movups	%xmm0, 0x30(%rsp)
               	cmpl	0x4(%rsi), %edx
               	jne	<addr>
               	leaq	0x8(%rsi), %rax
               	movq	%rdi, 0x28(%rsp)
               	movq	%rsi, 0x20(%rsp)
               	movq	%rcx, 0x18(%rsp)
               	movq	%r8, 0x10(%rsp)
               	movq	%r9, 0x8(%rsp)
               	movq	%rax, %rsi
               	leaq	0x30(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	0x28(%rsp), %rdi
               	movq	0x20(%rsp), %rsi
               	movq	0x18(%rsp), %rcx
               	movq	0x10(%rsp), %r8
               	movq	0x8(%rsp), %r9
               	testq	%rax, %rax
               	jne	<addr>
               	movl	0x18(%rsi), %edx
               	xorl	%eax, %eax
               	testl	%edx, %edx
               	jne	<addr>
               	cmpl	$0x0, 0x1c(%rsi)
               	sete	%al
               	movzbq	%al, %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	cmpl	0x18(%rsi), %r8d
               	jne	<addr>
               	cmpl	0x24(%rsi), %r9d
               	jne	<addr>
               	movl	0x50(%rsp), %eax
               	cmpl	0x20(%rsi), %eax
               	jne	<addr>
               	movl	0x58(%rsp), %eax
               	cmpl	0x1c(%rsi), %eax
               	je	<addr>
               	orl	%edi, <rip> # <addr>
               	addq	$0x48, %rsp
               	retq

<round_of>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0xc58, %rsp            # imm = 0xC58
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movl	$0xcccccccd, %r9d       # imm = 0xCCCCCCCD
               	movabsq	$0x2545f4914f6cdd1d, %r8 # imm = 0x2545F4914F6CDD1D
               	leaq	<rip>, %r10 # <addr>
               	xorl	%edx, %edx
               	movq	%rdx, %rcx
               	jmp	<addr>
               	movb	%al, -0x3bf8(%rbp,%rcx)
               	incq	%rcx
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%r8, %rax
               	movq	%rax, %rsi
               	shrq	$0x3d, %rsi
               	testl	%esi, %esi
               	jne	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rsi
               	imulq	%r9, %rsi
               	shrq	$0x22, %rsi
               	leaq	(%rsi,%rsi,4), %rsi
               	subq	%rsi, %rax
               	movzbq	(%r10,%rax), %rax
               	jmp	<addr>
               	movl	$0xcccccccd, %r9d       # imm = 0xCCCCCCCD
               	movabsq	$0x2545f4914f6cdd1d, %r8 # imm = 0x2545F4914F6CDD1D
               	leaq	<rip>, %r10 # <addr>
               	xorl	%edx, %edx
               	movq	%rdx, %rcx
               	jmp	<addr>
               	movb	%al, -0x3be8(%rbp,%rcx)
               	incq	%rcx
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%r8, %rax
               	movq	%rax, %rsi
               	shrq	$0x3d, %rsi
               	testl	%esi, %esi
               	jne	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rsi
               	imulq	%r9, %rsi
               	shrq	$0x22, %rsi
               	leaq	(%rsi,%rsi,4), %rsi
               	subq	%rsi, %rax
               	movzbq	(%r10,%rax), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	testb	$0x7, %al
               	jne	<addr>
               	leaq	-0x3be8(%rbp), %rdx
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	andq	$0x7, %rcx
               	addq	%rdx, %rcx
               	leaq	-0x3bf8(%rbp), %rdx
               	movl	(%rdx), %r10d
               	movl	%r10d, (%rcx)
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	andq	$0xf, %rdx
               	movslq	(%rcx,%rdx,4), %rbx
               	shrq	$0x18, %rax
               	andq	$0xf, %rax
               	movslq	(%rcx,%rax,4), %r14
               	movups	-0x3bf8(%rbp), %xmm14
               	movups	%xmm14, 0x70(%rsp)
               	movups	-0x3be8(%rbp), %xmm14
               	movups	%xmm14, 0x60(%rsp)
               	leaq	-0x3bf8(%rbp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bd8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	xorl	%edi, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	xorl	%edi, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	xorl	%edi, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	xorl	%edi, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	xorl	%edi, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	xorl	%edi, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	xorl	%edi, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3bd8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdx
               	negq	%rdx
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdx
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdx
               	cmovgq	%rax, %rdx
               	movq	%r14, %r8
               	negq	%r8
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %r8
               	movl	$0x10, %eax
               	cmpq	$0x10, %r8
               	cmovgq	%rax, %r8
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	xorl	%r9d, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3bd8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	xorl	%edx, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	xorl	%edx, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	xorl	%edx, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	xorl	%edx, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	xorl	%edx, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3bd8(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3b60(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x4, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3b60(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %edx
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %rdx
               	movq	%r14, %r8
               	negq	%r8
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %r8
               	movl	$0x10, %eax
               	cmpq	$0x10, %r8
               	cmovgq	%rax, %r8
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x4, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3b60(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x4, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3b60(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3ae8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x8, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x8, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x8, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x8, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x8, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x8, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x8, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x8, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3ae8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %edx
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %rdx
               	movq	%r14, %r8
               	negq	%r8
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %r8
               	movl	$0x10, %eax
               	cmpq	$0x10, %r8
               	cmovgq	%rax, %r8
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x8, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3ae8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x8, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x8, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x8, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x8, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x8, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x8, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x8, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3ae8(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0xc, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0xc, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3a70(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0xc, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xc, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xc, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xc, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xc, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xc, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xc, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xc, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3a70(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %edx
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %rdx
               	movq	%r14, %r8
               	negq	%r8
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %r8
               	movl	$0x10, %eax
               	cmpq	$0x10, %r8
               	cmovgq	%rax, %r8
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0xc, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3a70(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xc, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xc, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0xc, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xc, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xc, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0xc, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0xc, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3a70(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x10, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x10, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x39f8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x10, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x10, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x10, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x10, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x10, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x10, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x10, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x10, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x39f8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %edx
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %rdx
               	movq	%r14, %r8
               	negq	%r8
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %r8
               	movl	$0x10, %eax
               	cmpq	$0x10, %r8
               	cmovgq	%rax, %r8
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x10, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x39f8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movl	$0x10, %edx
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	cmpq	$0x10, %rdi
               	cmovgq	%rdx, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	cmpq	$0x10, %rax
               	movq	%rax, %r15
               	cmovgq	%rdx, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movl	$0x10, %edx
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	cmpq	$0x10, %rdi
               	cmovgq	%rdx, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x10, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x39f8(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x14, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x14, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3980(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x14, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x14, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x14, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x14, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x14, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x14, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x14, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x14, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3980(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %edx
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %rdx
               	movq	%r14, %r8
               	negq	%r8
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %r8
               	movl	$0x10, %eax
               	cmpq	$0x10, %r8
               	cmovgq	%rax, %r8
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x14, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3980(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x14, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x14, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x14, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x14, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x14, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x14, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x14, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3980(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x18, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x18, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3908(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x18, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x18, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x18, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x18, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x18, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x18, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x18, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x18, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3908(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %edx
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %rdx
               	movq	%r14, %r8
               	negq	%r8
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %r8
               	movl	$0x10, %eax
               	cmpq	$0x10, %r8
               	cmovgq	%rax, %r8
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x18, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3908(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x18, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x18, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x18, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x18, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x18, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x18, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x18, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3908(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x1c, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x1c, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3890(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x1c, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1c, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1c, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1c, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1c, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1c, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1c, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1c, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3890(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %edx
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %rdx
               	movq	%r14, %r8
               	negq	%r8
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %r8
               	movl	$0x10, %eax
               	cmpq	$0x10, %r8
               	cmovgq	%rax, %r8
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x1c, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3890(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1c, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1c, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x1c, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3890(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x20, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x20, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3818(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x20, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x20, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x20, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x20, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x20, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x20, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x20, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x20, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3818(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %edx
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %rdx
               	movq	%r14, %r8
               	negq	%r8
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %r8
               	movl	$0x10, %eax
               	cmpq	$0x10, %r8
               	cmovgq	%rax, %r8
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x20, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3818(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x20, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x20, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %edi
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3818(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x24, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x24, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x37a0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x24, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x24, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x24, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x24, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x24, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x24, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x24, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x24, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x37a0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdx
               	negq	%rdx
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdx
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdx
               	cmovgq	%rax, %rdx
               	movq	%r14, %r8
               	negq	%r8
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %r8
               	movl	$0x10, %eax
               	cmpq	$0x10, %r8
               	cmovgq	%rax, %r8
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x24, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x37a0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x24, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x24, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x24, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x24, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x24, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x24, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x24, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x37a0(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x28, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x28, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3728(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x28, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x28, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x28, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x28, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x28, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x28, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x28, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x28, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3728(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdx
               	negq	%rdx
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdx
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdx
               	cmovgq	%rax, %rdx
               	movq	%r14, %r8
               	negq	%r8
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %r8
               	movl	$0x10, %eax
               	cmpq	$0x10, %r8
               	cmovgq	%rax, %r8
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x28, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3728(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x28, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x28, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x28, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x28, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x28, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x28, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x28, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3728(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x2c, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x2c, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x36b0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x2c, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2c, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2c, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2c, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2c, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2c, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2c, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2c, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x36b0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdx
               	negq	%rdx
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdx
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdx
               	cmovgq	%rax, %rdx
               	movq	%r14, %r8
               	negq	%r8
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %r8
               	movl	$0x10, %eax
               	cmpq	$0x10, %r8
               	cmovgq	%rax, %r8
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x2c, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x36b0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2c, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2c, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x2c, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2c, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2c, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x2c, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x2c, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x36b0(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x30, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x30, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3638(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x30, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x30, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x30, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x30, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x30, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x30, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x30, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x30, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3638(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdx
               	negq	%rdx
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdx
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdx
               	cmovgq	%rax, %rdx
               	movq	%r14, %r8
               	negq	%r8
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %r8
               	movl	$0x10, %eax
               	cmpq	$0x10, %r8
               	cmovgq	%rax, %r8
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x30, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3638(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x30, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x30, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x30, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x30, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x30, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x30, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x30, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3638(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x34, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x34, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x35c0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x34, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x34, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x34, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x34, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x34, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x34, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x34, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x34, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x35c0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdx
               	negq	%rdx
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdx
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdx
               	cmovgq	%rax, %rdx
               	movq	%r14, %r8
               	negq	%r8
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %r8
               	movl	$0x10, %eax
               	cmpq	$0x10, %r8
               	cmovgq	%rax, %r8
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x34, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x35c0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x34, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x34, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x34, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x34, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x34, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x34, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x34, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x35c0(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x38, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x38, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3548(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x38, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x38, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x38, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x38, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x38, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x38, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x38, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x38, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3548(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdx
               	negq	%rdx
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdx
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdx
               	cmovgq	%rax, %rdx
               	movq	%r14, %r8
               	negq	%r8
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %r8
               	movl	$0x10, %eax
               	cmpq	$0x10, %r8
               	cmovgq	%rax, %r8
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x38, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3548(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x38, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x38, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x38, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x38, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x38, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x38, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x38, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3548(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x3c, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x3c, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x34d0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x3c, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3c, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3c, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3c, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3c, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3c, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3c, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3c, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x34d0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdx
               	negq	%rdx
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdx
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdx
               	cmovgq	%rax, %rdx
               	movq	%r14, %r8
               	negq	%r8
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %r8
               	movl	$0x10, %eax
               	cmpq	$0x10, %r8
               	cmovgq	%rax, %r8
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x3c, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x34d0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3c, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3c, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x3c, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3c, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3c, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x3c, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x3c, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x34d0(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x40, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x40, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3458(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x40, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x40, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x40, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x40, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x40, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x40, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x40, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x40, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3458(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdx
               	negq	%rdx
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdx
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdx
               	cmovgq	%rax, %rdx
               	movq	%r14, %r8
               	negq	%r8
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %r8
               	movl	$0x10, %eax
               	cmpq	$0x10, %r8
               	cmovgq	%rax, %r8
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x40, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3458(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x40, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x40, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x40, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x40, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x40, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x40, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x40, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3458(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x44, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x44, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x33e0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x44, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x44, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x44, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x44, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x44, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x44, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x44, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x44, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x33e0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdx
               	negq	%rdx
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdx
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdx
               	cmovgq	%rax, %rdx
               	movq	%r14, %r8
               	negq	%r8
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %r8
               	movl	$0x10, %eax
               	cmpq	$0x10, %r8
               	cmovgq	%rax, %r8
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x44, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x33e0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x44, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x44, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x44, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x44, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x44, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x44, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x44, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x33e0(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x48, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x48, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3368(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x48, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x48, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x48, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x48, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x48, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x48, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x48, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x48, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3368(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x48, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x48, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x48, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3368(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x48, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x48, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x48, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x48, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x48, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x48, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x48, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3368(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x4c, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x4c, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x32f0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x4c, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4c, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4c, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4c, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4c, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4c, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4c, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4c, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x32f0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x4c, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x4c, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x4c, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x32f0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4c, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4c, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x4c, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4c, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4c, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x4c, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x4c, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x32f0(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x50, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x50, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3278(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x50, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x50, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x50, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x50, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x50, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x50, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x50, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x50, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3278(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x50, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x50, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x50, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3278(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x50, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x50, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x50, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x50, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x50, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x50, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x50, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3278(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x54, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x54, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3200(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x54, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x54, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x54, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x54, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x54, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x54, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x54, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x54, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3200(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x54, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x54, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x54, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3200(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x54, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x54, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x54, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x54, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x54, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x54, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x54, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3200(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x58, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x58, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3188(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x58, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x58, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x58, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x58, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x58, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x58, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x58, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x58, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3188(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x58, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x58, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x58, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3188(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x58, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x58, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x58, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x58, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x58, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x58, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x58, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3188(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x5c, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x5c, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3110(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x5c, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5c, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5c, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5c, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5c, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5c, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5c, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5c, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3110(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x5c, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x5c, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x5c, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3110(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5c, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5c, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x5c, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5c, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5c, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x5c, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x5c, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3110(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x60, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x60, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3098(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x60, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x60, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x60, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x60, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x60, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x60, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x60, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x60, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3098(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x60, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x60, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x60, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3098(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x60, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x60, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x60, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r12
               	cmovneq	%rcx, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x60, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x48(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x60, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x40(%rsp)
               	movq	%rbx, %rax
               	negq	%rax
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rdi
               	movl	$0x60, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x60, %edx
               	callq	<addr>
               	cmpl	$0x10, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	subq	$0x10, %rsp
               	movq	0x48(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3098(%rbp), %rsi
               	movq	0x58(%rsp), %r8
               	movq	0x50(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x64, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x64, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3020(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x64, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x64, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x64, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x64, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x64, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x64, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x64, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x64, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x3020(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x64, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x64, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x64, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x3020(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x64, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x64, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rax
               	negq	%rax
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rax
               	movl	$0x10, %r15d
               	cmpq	$0x10, %rax
               	cmovleq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%r15, %rsi
               	movl	$0x64, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpl	$0x10, %r15d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	movq	%rdx, %r15
               	cmovneq	%rcx, %r15
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x64, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	setne	%r12b
               	movzbq	%r12b, %r12
               	movq	%rbx, %rdi
               	negq	%rdi
               	testl	%ebx, %ebx
               	cmovgeq	%rbx, %rdi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rdi
               	cmovgq	%rax, %rdi
               	movq	%r14, %rsi
               	negq	%rsi
               	testl	%r14d, %r14d
               	cmovgeq	%r14, %rsi
               	movl	$0x10, %eax
               	cmpq	$0x10, %rsi
               	cmovgq	%rax, %rsi
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x64, %edx
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0x1, %r10d
               	movq	%r10, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x64, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x64, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r13, %rdx
               	movq	%r12, %r8
               	movq	%r15, %rcx
               	movl	$0x10, %edi
               	leaq	-0x3020(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x68, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x68, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2fa8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x68, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x68, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x68, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x68, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x68, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x68, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x68, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x68, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x2fa8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x68, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x68, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x68, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2fa8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x68, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x68, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x68, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x68, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x68, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x68, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x68, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x10, %edi
               	leaq	-0x2fa8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x6c, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x6c, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2f30(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x6c, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6c, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6c, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6c, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6c, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6c, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6c, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6c, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x2f30(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x6c, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x6c, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x6c, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2f30(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6c, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6c, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6c, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6c, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6c, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6c, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6c, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x10, %edi
               	leaq	-0x2f30(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x70, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x70, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2eb8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x70, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x70, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x70, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x70, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x70, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x70, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x70, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x70, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x2eb8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x70, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x70, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x70, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2eb8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x70, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x70, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x70, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x70, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x70, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x70, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x70, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x10, %edi
               	leaq	-0x2eb8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x74, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x74, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2e40(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x74, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x74, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x74, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x74, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x74, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x74, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x74, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x74, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x2e40(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x74, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x74, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x74, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2e40(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x74, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x74, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x74, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x74, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x74, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x74, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x74, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x10, %edi
               	leaq	-0x2e40(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x78, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x78, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2dc8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x78, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x78, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x78, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x78, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x78, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x78, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x78, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x78, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x2dc8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x78, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x78, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x78, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2dc8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x78, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x78, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x78, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x78, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x78, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x78, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x78, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x10, %edi
               	leaq	-0x2dc8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x7c, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x7c, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2d50(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x7c, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7c, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7c, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7c, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7c, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7c, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7c, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7c, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x1, %edi
               	leaq	-0x2d50(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x7c, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x7c, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x7c, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2d50(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7c, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7c, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7c, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7c, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7c, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7c, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7c, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x10, %edi
               	leaq	-0x2d50(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x1, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x1, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2cd8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x1, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2cd8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x1, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x1, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x1, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2cd8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2cd8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x5, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x5, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2c60(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x5, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2c60(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x5, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x5, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x5, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2c60(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2c60(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x9, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x9, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2be8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x9, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x9, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x9, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x9, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x9, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x9, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x9, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x9, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2be8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x9, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x9, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x9, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2be8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x9, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x9, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x9, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x9, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x9, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x9, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x9, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2be8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0xd, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0xd, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2b70(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0xd, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xd, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xd, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xd, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xd, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xd, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xd, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xd, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2b70(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0xd, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0xd, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0xd, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2b70(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xd, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xd, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xd, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xd, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xd, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xd, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xd, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2b70(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x11, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x11, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2af8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x11, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x11, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x11, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x11, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x11, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x11, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x11, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x11, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2af8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x11, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x11, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x11, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2af8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x11, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x11, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x11, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x11, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x11, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x11, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x11, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2af8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x15, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x15, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2a80(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x15, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x15, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x15, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x15, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x15, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x15, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x15, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x15, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2a80(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x15, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x15, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x15, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2a80(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x15, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x15, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x15, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x15, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x15, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x15, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x15, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2a80(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x19, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x19, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2a08(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x19, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x19, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x19, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x19, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x19, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x19, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x19, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x19, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2a08(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x19, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x19, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x19, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2a08(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x19, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x19, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x19, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x19, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x19, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x19, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x19, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2a08(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x1d, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x1d, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2990(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x1d, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1d, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1d, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1d, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1d, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1d, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1d, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1d, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2990(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x1d, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x1d, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x1d, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2990(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1d, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1d, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1d, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1d, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1d, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1d, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1d, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2990(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x21, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x21, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2918(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x21, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x21, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x21, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x21, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x21, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x21, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x21, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x21, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2918(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x21, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x21, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x21, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2918(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x21, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x21, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x21, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x21, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x21, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x21, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x21, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2918(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x25, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x25, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x28a0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x25, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x25, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x25, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x25, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x25, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x25, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x25, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x25, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x28a0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x25, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x25, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x25, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x28a0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x25, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x25, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x25, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x25, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x25, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x25, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x25, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x28a0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x29, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x29, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2828(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x29, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x29, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x29, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x29, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x29, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x29, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x29, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x29, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2828(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x29, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x29, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x29, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2828(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x29, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x29, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x29, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x29, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x29, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x29, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x29, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2828(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x2d, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x2d, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x27b0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x2d, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2d, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2d, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2d, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2d, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2d, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2d, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2d, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x27b0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x2d, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x2d, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x2d, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x27b0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2d, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2d, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2d, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2d, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2d, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2d, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2d, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x27b0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x31, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x31, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2738(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x31, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x31, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x31, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x31, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x31, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x31, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x31, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x31, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2738(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x31, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x31, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x31, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2738(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x31, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x31, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x31, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x31, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x31, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x31, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x31, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2738(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x35, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x35, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x26c0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x35, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x35, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x35, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x35, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x35, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x35, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x35, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x35, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x26c0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x35, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x35, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x35, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x26c0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x35, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x35, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x35, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x35, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x35, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x35, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x35, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x26c0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x39, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x39, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2648(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x39, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x39, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x39, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x39, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x39, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x39, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x39, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x39, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2648(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x39, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x39, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x39, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2648(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x39, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x39, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x39, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x39, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x39, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x39, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x39, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2648(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x3d, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x3d, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x25d0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x3d, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3d, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3d, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3d, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3d, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3d, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3d, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x25d0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x3d, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x3d, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x3d, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x25d0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3d, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3d, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3d, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3d, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3d, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3d, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3d, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x25d0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x41, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x41, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2558(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x41, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x41, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x41, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x41, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x41, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x41, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x41, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x41, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2558(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x41, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x41, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x41, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2558(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x41, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x41, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x41, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x41, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x41, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x41, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x41, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2558(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x45, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x45, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x24e0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x45, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x45, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x45, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x45, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x45, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x45, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x45, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x45, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x24e0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x45, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x45, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x45, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x24e0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x45, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x45, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x45, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x45, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x45, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x45, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x45, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x24e0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x49, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x49, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2468(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x49, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x49, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x49, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x49, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x49, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x49, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x49, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x49, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2468(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x49, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x49, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x49, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2468(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x49, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x49, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x49, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x49, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x49, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x49, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x49, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2468(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x4d, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x4d, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x23f0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x4d, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4d, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4d, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4d, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4d, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4d, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4d, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4d, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x23f0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x4d, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x4d, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x4d, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x23f0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4d, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4d, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4d, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4d, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4d, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4d, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4d, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x23f0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x51, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x51, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2378(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x51, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x51, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x51, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x51, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x51, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x51, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x51, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x51, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2378(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x51, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x51, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x51, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2378(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x51, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x51, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x51, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x51, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x51, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x51, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x51, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2378(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x55, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x55, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2300(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x55, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x55, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x55, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x55, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x55, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x55, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x55, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x55, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2300(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x55, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x55, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x55, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2300(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x55, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x55, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x55, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x55, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x55, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x55, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x55, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2300(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x59, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x59, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2288(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x59, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x59, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x59, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x59, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x59, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x59, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x59, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x59, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2288(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x59, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x59, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x59, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2288(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x59, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x59, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x59, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x59, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x59, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x59, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x59, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2288(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x5d, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x5d, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2210(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x5d, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5d, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5d, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5d, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5d, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5d, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5d, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5d, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2210(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x5d, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x5d, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x5d, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2210(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5d, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5d, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5d, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5d, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5d, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5d, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5d, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2210(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x61, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x61, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2198(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x61, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x61, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x61, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x61, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x61, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x61, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x61, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x61, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2198(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x61, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x61, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x61, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2198(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x61, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x61, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x61, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x61, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x61, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x61, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x61, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2198(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x65, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x65, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2120(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x65, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x65, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x65, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x65, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x65, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x65, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x65, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x65, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2120(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x65, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x65, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x65, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2120(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x65, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x65, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x65, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x65, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x65, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x65, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x65, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2120(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x69, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x69, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x20a8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x69, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x69, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x69, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x69, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x69, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x69, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x69, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x69, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x20a8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x69, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x69, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x69, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x20a8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x69, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x69, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x69, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x69, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x69, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x69, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x69, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x20a8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x6d, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x6d, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2030(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x6d, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6d, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6d, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6d, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6d, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6d, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6d, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6d, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x2030(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x6d, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x6d, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x6d, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2030(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6d, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6d, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6d, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6d, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6d, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6d, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6d, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x2030(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x71, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x71, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1fb8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x71, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x71, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x71, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x71, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x71, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x71, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x71, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x71, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x1fb8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x71, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x71, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x71, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1fb8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x71, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x71, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x71, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x71, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x71, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x71, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x71, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x1fb8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x75, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x75, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1f40(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x75, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x75, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x75, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x75, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x75, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x75, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x75, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x75, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x1f40(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x75, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x75, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x75, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1f40(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x75, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x75, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x75, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x75, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x75, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x75, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x75, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x1f40(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x79, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x79, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1ec8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x79, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x79, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x79, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x79, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x79, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x79, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x79, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x79, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x1ec8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x79, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x79, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x79, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1ec8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x79, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x79, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x79, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x79, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x79, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x79, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x79, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x1ec8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x7d, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x7d, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1e50(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x7d, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7d, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7d, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7d, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7d, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7d, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7d, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7d, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x2, %edi
               	leaq	-0x1e50(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x7d, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x7d, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x7d, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1e50(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7d, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7d, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7d, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7d, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7d, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7d, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7d, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x20, %edi
               	leaq	-0x1e50(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1dd8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x2, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1dd8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x2, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1dd8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1dd8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x6, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x6, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1d60(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x6, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1d60(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x6, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x6, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x6, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1d60(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1d60(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0xa, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0xa, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1ce8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0xa, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xa, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xa, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xa, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xa, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xa, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xa, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xa, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1ce8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0xa, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0xa, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0xa, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1ce8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xa, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xa, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xa, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xa, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xa, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xa, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xa, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1ce8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0xe, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0xe, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1c70(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0xe, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xe, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xe, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xe, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xe, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xe, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xe, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xe, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1c70(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0xe, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0xe, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0xe, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1c70(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xe, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xe, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xe, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xe, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xe, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xe, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xe, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1c70(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x12, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x12, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1bf8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x12, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x12, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x12, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x12, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x12, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x12, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x12, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x12, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1bf8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x12, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x12, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x12, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1bf8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x12, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x12, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x12, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x12, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x12, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x12, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x12, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1bf8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x16, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x16, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1b80(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x16, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x16, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x16, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x16, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x16, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x16, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x16, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x16, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1b80(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x16, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x16, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x16, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1b80(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x16, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x16, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x16, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x16, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x16, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x16, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x16, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1b80(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x1a, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x1a, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1b08(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x1a, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1a, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1a, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1a, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1a, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1a, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1a, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1a, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1b08(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x1a, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x1a, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x1a, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1b08(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1a, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1a, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1a, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1a, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1a, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1a, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1a, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1b08(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x1e, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x1e, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1a90(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x1e, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1e, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1e, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1e, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1e, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1e, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1e, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1e, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1a90(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x1e, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x1e, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x1e, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1a90(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1e, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1e, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1e, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1e, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1e, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1e, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1e, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1a90(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x22, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x22, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1a18(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x22, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x22, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x22, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x22, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x22, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x22, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x22, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x22, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1a18(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x22, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x22, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x22, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1a18(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x22, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x22, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x22, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x22, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x22, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x22, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x22, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1a18(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x26, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x26, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x19a0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x26, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x26, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x26, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x26, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x26, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x26, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x26, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x26, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x19a0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x26, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x26, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x26, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x19a0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x26, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x26, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x26, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x26, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x26, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x26, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x26, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x19a0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x2a, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x2a, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1928(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x2a, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2a, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2a, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2a, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2a, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2a, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2a, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2a, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1928(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x2a, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x2a, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x2a, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1928(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2a, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2a, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2a, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2a, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2a, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2a, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2a, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1928(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x2e, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x2e, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x18b0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x2e, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2e, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2e, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2e, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2e, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2e, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2e, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2e, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x18b0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x2e, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x2e, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x2e, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x18b0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2e, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2e, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2e, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2e, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2e, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2e, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2e, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x18b0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x32, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x32, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1838(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x32, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x32, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x32, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x32, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x32, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x32, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x32, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x32, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1838(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x32, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x32, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x32, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1838(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x32, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x32, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x32, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x32, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x32, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x32, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x32, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1838(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x36, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x36, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x17c0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x36, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x36, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x36, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x36, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x36, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x36, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x36, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x36, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x17c0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x36, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x36, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x36, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x17c0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x36, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x36, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x36, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x36, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x36, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x36, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x36, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x17c0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x3a, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x3a, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1748(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x3a, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3a, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3a, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3a, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3a, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3a, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3a, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3a, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1748(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x3a, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x3a, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x3a, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1748(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3a, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3a, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3a, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3a, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3a, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3a, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3a, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1748(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x3e, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x3e, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x16d0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x3e, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3e, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3e, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3e, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3e, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3e, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3e, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3e, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x16d0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x3e, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x3e, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x3e, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x16d0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3e, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3e, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3e, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3e, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3e, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3e, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3e, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x16d0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x42, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x42, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1658(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x42, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x42, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x42, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x42, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x42, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x42, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x42, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x42, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1658(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x42, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x42, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x42, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1658(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x42, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x42, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x42, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x42, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x42, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x42, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x42, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1658(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x46, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x46, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x15e0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x46, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x46, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x46, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x46, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x46, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x46, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x46, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x46, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x15e0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x46, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x46, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x46, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x15e0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x46, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x46, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x46, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x46, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x46, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x46, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x46, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x15e0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x4a, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x4a, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1568(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x4a, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4a, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4a, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4a, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4a, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4a, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4a, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4a, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1568(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x4a, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x4a, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x4a, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1568(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4a, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4a, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4a, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4a, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4a, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4a, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4a, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1568(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x4e, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x4e, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x14f0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x4e, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4e, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4e, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4e, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4e, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4e, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4e, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4e, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x14f0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x4e, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x4e, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x4e, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x14f0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4e, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4e, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4e, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4e, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4e, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4e, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4e, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x14f0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x52, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x52, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1478(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x52, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x52, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x52, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x52, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x52, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x52, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x52, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x52, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1478(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x52, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x52, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x52, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1478(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x52, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x52, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x52, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x52, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x52, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x52, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x52, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1478(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x56, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x56, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1400(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x56, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x56, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x56, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x56, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x56, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x56, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x56, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x56, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1400(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x56, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x56, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x56, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1400(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x56, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x56, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x56, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x56, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x56, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x56, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x56, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1400(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x5a, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x5a, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1388(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x5a, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5a, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5a, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5a, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5a, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5a, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5a, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5a, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1388(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x5a, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x5a, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x5a, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1388(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5a, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5a, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5a, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5a, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5a, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5a, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5a, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1388(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x5e, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x5e, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1310(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x5e, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5e, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5e, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5e, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5e, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5e, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5e, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5e, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1310(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x5e, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x5e, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x5e, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1310(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5e, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5e, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5e, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5e, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5e, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5e, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5e, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1310(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x62, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x62, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1298(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x62, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x62, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x62, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x62, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x62, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x62, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x62, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x62, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1298(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x62, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x62, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x62, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1298(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x62, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x62, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x62, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x62, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x62, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x62, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x62, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1298(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x66, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x66, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1220(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x66, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x66, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x66, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x66, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x66, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x66, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x66, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x66, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1220(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x66, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x66, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x66, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1220(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x66, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x66, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x66, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x66, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x66, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x66, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x66, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1220(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x6a, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x6a, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x11a8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x6a, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6a, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6a, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6a, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6a, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6a, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6a, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6a, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x11a8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x6a, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x6a, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x6a, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x11a8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6a, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6a, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6a, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6a, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6a, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6a, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6a, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x11a8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x6e, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x6e, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1130(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x6e, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6e, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6e, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6e, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6e, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6e, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6e, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6e, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1130(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x6e, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x6e, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x6e, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1130(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6e, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6e, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6e, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6e, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6e, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6e, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6e, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1130(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x72, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x72, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x10b8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x72, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x72, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x72, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x72, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x72, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x72, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x72, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x72, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x10b8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x72, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x72, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x72, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x10b8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x72, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x72, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x72, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x72, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x72, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x72, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x72, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x10b8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x76, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x76, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1040(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x76, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x76, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x76, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x76, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x76, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x76, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x76, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x76, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0x1040(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x76, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x76, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x76, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1040(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x76, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x76, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x76, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x76, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x76, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x76, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x76, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0x1040(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x7a, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x7a, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0xfc8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x7a, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7a, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7a, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7a, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7a, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7a, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7a, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7a, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0xfc8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x7a, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x7a, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x7a, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0xfc8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7a, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7a, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7a, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7a, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7a, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7a, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7a, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0xfc8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x7e, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x7e, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0xf50(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x7e, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7e, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7e, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7e, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7e, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7e, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7e, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7e, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x4, %edi
               	leaq	-0xf50(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x7e, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x7e, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x7e, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0xf50(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7e, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7e, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7e, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7e, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7e, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7e, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7e, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x40, %edi
               	leaq	-0xf50(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x3, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x3, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0xed8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x3, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0xed8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x3, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x3, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x3, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0xed8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0xed8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x7, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x7, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0xe60(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x7, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0xe60(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x7, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x7, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x7, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0xe60(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0xe60(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0xb, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0xb, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0xde8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0xb, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xb, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xb, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xb, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xb, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xb, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xb, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xb, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0xde8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0xb, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0xb, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0xb, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0xde8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xb, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xb, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xb, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xb, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xb, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xb, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xb, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0xde8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0xf, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0xf, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0xd70(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0xf, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xf, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xf, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xf, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xf, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xf, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xf, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0xf, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0xd70(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0xf, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0xf, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0xf, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0xd70(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xf, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xf, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xf, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xf, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xf, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xf, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0xf, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0xd70(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x13, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x13, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0xcf8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x13, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x13, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x13, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x13, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x13, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x13, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x13, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x13, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0xcf8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x13, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x13, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x13, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0xcf8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x13, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x13, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x13, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x13, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x13, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x13, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x13, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0xcf8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x17, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x17, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0xc80(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x17, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x17, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x17, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x17, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x17, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x17, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x17, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x17, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0xc80(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x17, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x17, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x17, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0xc80(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x17, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x17, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x17, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x17, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x17, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x17, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x17, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0xc80(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x1b, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x1b, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0xc08(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x1b, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1b, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1b, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1b, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1b, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1b, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1b, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1b, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0xc08(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x1b, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x1b, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x1b, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0xc08(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1b, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1b, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1b, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1b, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1b, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1b, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1b, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0xc08(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x1f, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x1f, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0xb90(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x1f, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1f, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1f, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1f, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1f, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1f, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1f, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x1f, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0xb90(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x1f, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x1f, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x1f, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0xb90(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1f, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1f, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1f, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1f, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1f, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1f, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x1f, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0xb90(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x23, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x23, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0xb18(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x23, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x23, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x23, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x23, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x23, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x23, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x23, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x23, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0xb18(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x23, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x23, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x23, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0xb18(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x23, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x23, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x23, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x23, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x23, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x23, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x23, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0xb18(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x27, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x27, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0xaa0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x27, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x27, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x27, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x27, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x27, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x27, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x27, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x27, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0xaa0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x27, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x27, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x27, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0xaa0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x27, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x27, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x27, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x27, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x27, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x27, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x27, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0xaa0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x2b, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x2b, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0xa28(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x2b, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2b, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2b, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2b, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2b, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2b, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2b, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2b, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0xa28(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x2b, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x2b, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x2b, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0xa28(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2b, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2b, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2b, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2b, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2b, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2b, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2b, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0xa28(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x2f, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x2f, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x9b0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x2f, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2f, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2f, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2f, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2f, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2f, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2f, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x2f, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x9b0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x2f, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x2f, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x2f, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x9b0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2f, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2f, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2f, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2f, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2f, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2f, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x2f, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x9b0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x33, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x33, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x938(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x33, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x33, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x33, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x33, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x33, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x33, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x33, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x33, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x938(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x33, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x33, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x33, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x938(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x33, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x33, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x33, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x33, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x33, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x33, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x33, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x938(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x37, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x37, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x8c0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x37, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x37, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x37, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x37, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x37, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x37, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x37, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x37, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x8c0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x37, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x37, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x37, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x8c0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x37, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x37, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x37, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x37, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x37, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x37, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x37, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x8c0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x3b, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x3b, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x848(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x3b, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3b, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3b, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3b, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3b, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3b, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3b, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3b, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x848(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x3b, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x3b, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x3b, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x848(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3b, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3b, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3b, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3b, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3b, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3b, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3b, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x848(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x3f, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x3f, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x7d0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x3f, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3f, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3f, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3f, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3f, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3f, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3f, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x3f, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x7d0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x3f, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x3f, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x3f, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x7d0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3f, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3f, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3f, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3f, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3f, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3f, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x3f, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x7d0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x43, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x43, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x758(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x43, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x43, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x43, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x43, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x43, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x43, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x43, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x43, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x758(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x43, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x43, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x43, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x758(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x43, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x43, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x43, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x43, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x43, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x43, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x43, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x758(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x47, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x47, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x6e0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x47, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x47, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x47, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x47, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x47, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x47, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x47, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x47, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x6e0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x47, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x47, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x47, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x6e0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x47, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x47, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x47, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x47, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x47, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x47, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x47, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x6e0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x4b, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x4b, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x668(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x4b, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4b, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4b, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4b, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4b, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4b, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4b, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4b, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x668(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x4b, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x4b, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x4b, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x668(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4b, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4b, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4b, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4b, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4b, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4b, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4b, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x668(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x4f, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x4f, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x5f0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x4f, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4f, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4f, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4f, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4f, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4f, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4f, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x4f, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x5f0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x4f, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x4f, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x4f, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x5f0(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4f, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4f, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4f, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4f, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4f, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4f, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x4f, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x5f0(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x53, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x53, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x578(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x53, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x53, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x53, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x53, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x53, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x53, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x53, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x53, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x578(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x53, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x53, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x53, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x578(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x53, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x53, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x53, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x53, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x53, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x53, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x53, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x578(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x57, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x57, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x500(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x57, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x57, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x57, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x57, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x57, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x57, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x57, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x57, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x500(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x57, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x57, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x57, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x500(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x57, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x57, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x57, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x57, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x57, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x57, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x57, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x500(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x5b, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x5b, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x488(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x5b, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5b, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5b, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5b, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5b, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5b, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5b, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5b, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x488(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x5b, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x5b, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x5b, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x488(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5b, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5b, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5b, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5b, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5b, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5b, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5b, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x488(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x5f, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x5f, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x410(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x5f, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5f, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5f, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5f, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5f, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5f, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5f, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x5f, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x410(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x5f, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x5f, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x5f, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x410(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5f, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5f, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5f, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5f, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5f, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5f, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x5f, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x410(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x63, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x63, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x398(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x63, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x63, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x63, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x63, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x63, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x63, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x63, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x63, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x398(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x63, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x63, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x63, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x398(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x63, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x63, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x63, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x63, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x63, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x63, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x63, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x398(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x67, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x67, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x320(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x67, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x67, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x67, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x67, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x67, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x67, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x67, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x67, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x320(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x67, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x67, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x67, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x320(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x67, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x67, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x67, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x67, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x67, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x67, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x67, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x320(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x6b, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x6b, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x2a8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x6b, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6b, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6b, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6b, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6b, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6b, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6b, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6b, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x2a8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x6b, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x6b, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x6b, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x2a8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6b, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6b, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6b, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6b, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6b, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6b, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6b, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x2a8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x6f, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x6f, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x230(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x6f, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6f, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6f, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6f, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6f, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6f, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6f, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x6f, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x230(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x6f, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x6f, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x6f, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x230(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6f, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6f, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6f, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6f, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6f, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6f, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x6f, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x230(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x73, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x73, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x1b8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x73, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x73, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x73, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x73, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x73, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x73, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x73, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x73, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x1b8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x73, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x73, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x73, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x1b8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x73, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x73, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x73, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x73, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x73, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x73, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x73, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x1b8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x77, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x77, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x140(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x77, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x77, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x77, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x77, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x77, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x77, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x77, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x77, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x140(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x77, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x77, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x77, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x140(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x77, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x77, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x77, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x77, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x77, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x77, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x77, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x140(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x7b, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x7b, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0xc8(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x7b, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7b, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7b, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7b, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7b, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7b, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7b, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7b, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0xc8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x7b, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x7b, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x7b, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0xc8(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7b, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7b, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7b, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7b, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7b, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7b, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7b, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0xc8(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	leaq	-0x3bf8(%rbp), %rdi
               	movl	$0x7f, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x3be8(%rbp), %rdi
               	movl	$0x7f, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x50(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x7f, %r9d
               	callq	<addr>
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7f, %edi
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7f, %edi
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7f, %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7f, %edi
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7f, %edi
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7f, %edi
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movl	$0x7f, %edi
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x8, %edi
               	leaq	-0x50(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	movq	%rbx, %rdi
               	movl	$0x7f, %esi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r14, %rdi
               	movl	$0x7f, %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%r15, %rdx
               	leaq	-0x3bb0(%rbp), %rdi
               	leaq	-0x3bf8(%rbp), %rsi
               	leaq	-0x3be8(%rbp), %rcx
               	movl	$0x7f, %r9d
               	callq	<addr>
               	leaq	-0x3bb0(%rbp), %rax
               	leaq	-0x50(%rbp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movq	0x20(%rax), %r10
               	movq	%r10, 0x20(%rcx)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7f, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7f, %edx
               	callq	<addr>
               	movups	%xmm0, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7f, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7f, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7f, %edx
               	callq	<addr>
               	movq	%rax, 0x48(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7f, %edx
               	callq	<addr>
               	movq	%rax, 0x40(%rsp)
               	movups	0x70(%rsp), %xmm0
               	movups	0x60(%rsp), %xmm1
               	movq	%rbx, %rdi
               	movq	%r14, %rsi
               	movl	$0x7f, %edx
               	callq	<addr>
               	subq	$0x10, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movups	0x60(%rsp), %xmm0
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	movl	$0x80, %edi
               	leaq	-0x50(%rbp), %rsi
               	movq	0x58(%rsp), %r9
               	callq	<addr>
               	addq	$0x10, %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<main>:
               	pushq	%rbx
               	xorl	%ebx, %ebx
               	callq	<addr>
               	incl	%ebx
               	cmpl	$0xc8, %ebx
               	jl	<addr>
               	movl	<rip>, %eax # <addr>
               	popq	%rbx
               	retq
