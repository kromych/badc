
word_index_addressing.x64:	file format elf64-x86-64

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

<get8s>:
               	movslq	%esi, %rsi
               	movsbq	(%rdi,%rsi), %rax
               	retq

<get8u>:
               	movslq	%esi, %rsi
               	movzbq	(%rdi,%rsi), %rax
               	retq

<get16s>:
               	movslq	%esi, %rsi
               	movswq	(%rdi,%rsi,2), %rax
               	retq

<get16u>:
               	movslq	%esi, %rsi
               	movzwq	(%rdi,%rsi,2), %rax
               	retq

<get32s>:
               	movslq	%esi, %rsi
               	movslq	(%rdi,%rsi,4), %rax
               	retq

<get32u>:
               	movslq	%esi, %rsi
               	movl	(%rdi,%rsi,4), %eax
               	retq

<get64>:
               	movslq	%esi, %rsi
               	movq	(%rdi,%rsi,8), %rax
               	retq

<put8>:
               	movslq	%esi, %rsi
               	movb	$-0x38, (%rdi,%rsi)
               	retq

<put16>:
               	movslq	%esi, %rsi
               	movw	$0x9c40, (%rdi,%rsi,2)  # imm = 0x9C40
               	retq

<put32>:
               	movslq	%esi, %rsi
               	movl	$0xfffffffb, (%rdi,%rsi,4) # imm = 0xFFFFFFFB
               	retq

<put64>:
               	movslq	%esi, %rsi
               	movq	$-0x6, (%rdi,%rsi,8)
               	retq

<getu>:
               	movl	%esi, %eax
               	movslq	(%rdi,%rax,4), %rax
               	retq

<putu>:
               	movl	%esi, %eax
               	movq	$0x21, (%rdi,%rax,8)
               	retq

<wrapped_int>:
               	leal	(%rsi,%rdx), %eax
               	movslq	%eax, %rax
               	movslq	(%rdi,%rax,4), %rax
               	retq

<wrapped_unsigned>:
               	leal	(%rsi,%rdx), %eax
               	movl	%eax, %eax
               	movq	(%rdi,%rax,8), %rax
               	retq

<index_and_value>:
               	leal	(%rsi,%rdx), %eax
               	movslq	%eax, %rax
               	movslq	(%rdi,%rax,4), %rcx
               	addq	%rcx, %rax
               	retq

<swap>:
               	movslq	%esi, %rsi
               	movslq	%edx, %rdx
               	movl	(%rdi,%rsi,4), %eax
               	movl	(%rdi,%rdx,4), %ecx
               	movl	%ecx, (%rdi,%rsi,4)
               	movl	%eax, (%rdi,%rdx,4)
               	retq

<sum_down>:
               	movslq	%esi, %rsi
               	xorl	%eax, %eax
               	leaq	-0x1(%rsi), %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	movswq	(%rdi,%rcx,2), %rdx
               	addq	%rdx, %rax
               	decq	%rcx
               	nopl	(%rax,%rax)
               	testl	%ecx, %ecx
               	jge	<addr>
               	retq

<sum_from>:
               	xorl	%eax, %eax
               	cmpl	%ecx, %edx
               	jae	<addr>
               	leal	(%rsi,%rdx), %r8d
               	movl	%r8d, %r8d
               	movzbq	(%rdi,%r8), %r8
               	addq	%r8, %rax
               	incl	%edx
               	cmpl	%ecx, %edx
               	jb	<addr>
               	retq

<main>:
               	pushq	%rax
               	leaq	<rip>, %rax # <addr>
               	leaq	0x7(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x7(%rax), %esi
               	callq	<addr>
               	cmpq	$-0x80, %rax
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x4(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x2(%rax), %esi
               	callq	<addr>
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	leal	0x7(%rax), %esi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpq	$0x7f, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x7(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x1(%rax), %esi
               	callq	<addr>
               	cmpq	$0xff, %rax
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x5(%rax), %esi
               	callq	<addr>
               	cmpq	$0x80, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0xe(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x7(%rax), %esi
               	callq	<addr>
               	cmpq	$-0x8000, %rax          # imm = 0x8000
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x2(%rax), %esi
               	callq	<addr>
               	cmpq	$-0x1, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0xe(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x1(%rax), %esi
               	callq	<addr>
               	cmpq	$0xffff, %rax           # imm = 0xFFFF
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x10(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x5(%rax), %esi
               	callq	<addr>
               	cmpq	$0x8000, %rax           # imm = 0x8000
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x1c(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x7(%rax), %esi
               	callq	<addr>
               	cmpq	$-0x80000000, %rax      # imm = 0x80000000
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x10(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x2(%rax), %esi
               	callq	<addr>
               	cmpq	$-0x1, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x1c(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x1(%rax), %esi
               	callq	<addr>
               	movl	$0xffffffff, %r11d      # imm = 0xFFFFFFFF
               	cmpq	%r11, %rax
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x20(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x5(%rax), %esi
               	callq	<addr>
               	movl	$0x80000000, %r11d      # imm = 0x80000000
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x38(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x7(%rax), %esi
               	callq	<addr>
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x40(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x2(%rax), %esi
               	callq	<addr>
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x8(%rax), %esi
               	movl	$0xc8, %edx
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x10(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x8(%rax), %esi
               	movl	$0x9c40, %edx           # imm = 0x9C40
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x20(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x8(%rax), %esi
               	movq	$-0x5, %rdx
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x40(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x8(%rax), %esi
               	movq	$-0x6, %rdx
               	callq	<addr>
               	movsbq	<rip>, %rax # <addr>
               	cmpl	$-0x38, %eax
               	jne	<addr>
               	movswq	<rip>, %rax # <addr>
               	cmpl	$0xffff9c40, %eax       # imm = 0xFFFF9C40
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$-0x5, %eax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$-0x6, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	popq	%r11
               	retq
               	movsbq	<rip>, %rax # <addr>
               	cmpl	$-0x2, %eax
               	jne	<addr>
               	movswq	<rip>, %rax # <addr>
               	cmpl	$-0x2, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$-0x2, %eax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$-0x2, %rax
               	je	<addr>
               	movl	$0x9, %eax
               	popq	%r11
               	retq
               	movl	<rip>, %eax # <addr>
               	leal	0x7(%rax), %esi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpq	$0x7fffffff, %rax       # imm = 0x7FFFFFFF
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	leal	0x1(%rax), %esi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpq	$-0x2, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	popq	%r11
               	retq
               	movl	<rip>, %eax # <addr>
               	leal	0x3(%rax), %esi
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x21, %edx
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x21, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x1, %rax
               	je	<addr>
               	movl	$0xb, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x10(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	0x7fffffff(%rax), %esi
               	movl	<rip>, %eax # <addr>
               	leal	0x7fffffff(%rax), %edx
               	callq	<addr>
               	cmpq	$-0x1, %rax
               	je	<addr>
               	movl	$0xc, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x10(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x80000000(%rax), %esi
               	movl	<rip>, %eax # <addr>
               	leal	-0x80000000(%rax), %edx
               	callq	<addr>
               	cmpq	$0x1, %rax
               	je	<addr>
               	movl	$0xd, %eax
               	popq	%r11
               	retq
               	movl	<rip>, %eax # <addr>
               	leal	-0x1(%rax), %esi
               	movl	<rip>, %eax # <addr>
               	leal	0x3(%rax), %edx
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpq	$-0x1, %rax
               	je	<addr>
               	movl	$0xe, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x10(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	0x7fffffff(%rax), %esi
               	movl	<rip>, %eax # <addr>
               	leal	0x7fffffff(%rax), %edx
               	callq	<addr>
               	cmpq	$-0x3, %rax
               	je	<addr>
               	movl	$0xf, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x10(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	0x1(%rax), %esi
               	movl	<rip>, %eax # <addr>
               	leal	0x2(%rax), %edx
               	callq	<addr>
               	movl	$0x80000002, %r11d      # imm = 0x80000002
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x10, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x10(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	-0x3(%rax), %esi
               	movl	<rip>, %eax # <addr>
               	leal	0x3(%rax), %edx
               	callq	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$-0x2, %eax
               	je	<addr>
               	movl	$0x11, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x2(%rax), %rdi
               	movl	<rip>, %eax # <addr>
               	leal	0x7(%rax), %esi
               	callq	<addr>
               	cmpq	$0xfffd, %rax           # imm = 0xFFFD
               	je	<addr>
               	movl	$0x12, %eax
               	popq	%r11
               	retq
               	movl	<rip>, %esi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x13, %eax
               	popq	%r11
               	retq
               	movl	<rip>, %eax # <addr>
               	leal	-0x4(%rax), %esi
               	movl	<rip>, %eax # <addr>
               	leal	0x4(%rax), %edx
               	movl	<rip>, %eax # <addr>
               	leal	0x8(%rax), %ecx
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpq	$0x100, %rax            # imm = 0x100
               	je	<addr>
               	movl	$0x14, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
