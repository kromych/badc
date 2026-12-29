
byte_reversal_by_shifts.x64:	file format elf64-x86-64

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

<staged64>:
               	movq	%rdi, %rax
               	bswapq	%rax
               	retq

<terms64>:
               	movq	%rdi, %rax
               	bswapq	%rax
               	retq

<masks32>:
               	movl	%edi, %eax
               	bswapl	%eax
               	retq

<shifts32>:
               	movl	%edi, %eax
               	bswapl	%eax
               	retq

<signed32>:
               	movl	%edi, %eax
               	bswapl	%eax
               	retq

<pair16>:
               	movzwl	%di, %eax
               	rolw	$0x8, %ax
               	retq

<sum16>:
               	movzwl	%di, %eax
               	rolw	$0x8, %ax
               	retq

<halves32>:
               	movl	%edi, %eax
               	andl	$0xff00ff, %eax         # imm = 0xFF00FF
               	shll	$0x8, %eax
               	movl	$0xff00ff00, %ecx       # imm = 0xFF00FF00
               	andq	%rdi, %rcx
               	shrq	$0x8, %rcx
               	orl	%ecx, %eax
               	retq

<rotate64>:
               	rorq	$0x8, %rdi
               	movq	%rdi, %rax
               	retq

<widened32>:
               	movl	%edi, %eax
               	bswapl	%eax
               	movslq	%eax, %rax
               	retq

<main>:
               	pushq	%rax
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movabsq	$0x123456789abcdef, %rbx # imm = 0x123456789ABCDEF
               	xorl	%ebp, %ebp
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rbx, %rdx
               	shrq	$0x8, %rdx
               	movq	%rbx, %rsi
               	shrq	$0x10, %rsi
               	movq	%rbx, %rdi
               	shrq	$0x18, %rdi
               	movl	%ebx, %ecx
               	shll	$0x8, %ecx
               	andl	$0xff, %edx
               	orl	%edx, %ecx
               	shll	$0x8, %ecx
               	andl	$0xff, %esi
               	orl	%esi, %ecx
               	shll	$0x8, %ecx
               	andl	$0xff, %edi
               	movl	%ecx, %r15d
               	orl	%edi, %r15d
               	movq	%rbx, %r14
               	bswapq	%r14
               	cmpq	%r14, %rax
               	jne	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	cmpq	%r14, %rax
               	jne	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	movl	%ebx, %r14d
               	bswapl	%r14d
               	cmpl	%r14d, %eax
               	jne	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	nopl	(%rax)
               	cmpl	%r14d, %eax
               	jne	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	cmpl	%r14d, %eax
               	jne	<addr>
               	movl	%ebx, %edi
               	andl	$0xffff, %edi           # imm = 0xFFFF
               	callq	<addr>
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	movzwl	%bx, %ecx
               	rolw	$0x8, %cx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movl	%ebx, %edi
               	andl	$0xffff, %edi           # imm = 0xFFFF
               	callq	<addr>
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	movzwl	%bx, %ecx
               	rolw	$0x8, %cx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	movl	%ebx, %ecx
               	movzwl	%bx, %edx
               	rolw	$0x8, %dx
               	movq	%rcx, %rsi
               	shrq	$0x10, %rsi
               	shll	$0x18, %esi
               	orl	%esi, %edx
               	shrq	$0x18, %rcx
               	shll	$0x10, %ecx
               	orl	%ecx, %edx
               	cmpl	%edx, %eax
               	jne	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	rorxq	$0x8, %rbx, %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%r15d, %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movabsq	$0x5851f42d4c957f2d, %rax # imm = 0x5851F42D4C957F2D
               	imulq	%rbx, %rax
               	movabsq	$0x14057b7ef767814f, %rbx # imm = 0x14057B7EF767814F
               	addq	%rax, %rbx
               	movq	%rbx, %rax
               	shrq	$0x1d, %rax
               	xorq	%rax, %rbx
               	incl	%ebp
               	cmpl	$0x1000, %ebp           # imm = 0x1000
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	movl	$0xa, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	movl	$0x9, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	movl	$0x8, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	movl	$0x7, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	movl	$0x6, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	movl	$0x5, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	movl	$0x4, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
