
ssa_call_result_spill.x64:	file format elf64-x86-64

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

<ch>:
               	andq	%rdi, %rsi
               	notq	%rdi
               	andq	%rdx, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rax
               	retq

<bs1>:
               	rorxq	$0xe, %rdi, %rax
               	rorxq	$0x12, %rdi, %rcx
               	xorq	%rcx, %rax
               	rorq	$0x29, %rdi
               	xorq	%rdi, %rax
               	retq

<main>:
               	subq	$0x28, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movl	$0x100, %r14d           # imm = 0x100
               	movl	$0x200, %r10d           # imm = 0x200
               	movq	%r10, 0x38(%rsp)
               	movl	$0x400, %r10d           # imm = 0x400
               	movq	%r10, 0x40(%rsp)
               	movl	$0x800, %r10d           # imm = 0x800
               	movq	%r10, 0x48(%rsp)
               	movl	$0x1000, %ebp           # imm = 0x1000
               	movl	$0x2000, %r13d          # imm = 0x2000
               	movl	$0x4000, %r15d          # imm = 0x4000
               	movl	$0x8000, %r12d          # imm = 0x8000
               	xorl	%ebx, %ebx
               	movq	<rip>, %rax # <addr>
               	movq	%rbp, %rdi
               	callq	*%rax
               	movq	%rax, 0x30(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rbp, %rdi
               	movq	%r15, %rdx
               	movq	%r13, %rsi
               	callq	*%rax
               	movq	%rax, %r10
               	movq	0x30(%rsp), %rax
               	addq	%r10, %rax
               	addq	%rax, %r12
               	movq	<rip>, %rax # <addr>
               	movq	%r14, %rdi
               	callq	*%rax
               	movq	0x48(%rsp), %rcx
               	addq	%r12, %rcx
               	addq	%r12, %rax
               	incl	%ebx
               	movq	%r15, %r12
               	movq	%r13, %r15
               	movq	%rbp, %r13
               	movq	%rcx, %rbp
               	movq	0x40(%rsp), %r11
               	movq	%r11, 0x48(%rsp)
               	movq	0x38(%rsp), %r11
               	movq	%r11, 0x40(%rsp)
               	movq	%r14, 0x38(%rsp)
               	movq	%rax, %r14
               	cmpl	$0x4, %ebx
               	jl	<addr>
               	movabsq	$0x30a55d88de61bb19, %r11 # imm = 0x30A55D88DE61BB19
               	movq	%r14, %rax
               	cmpq	%r11, %r14
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x28, %rsp
               	retq
               	movabsq	$0x440000080000c800, %r11 # imm = 0x440000080000C800
               	movq	%r12, %rax
               	cmpq	%r11, %r12
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x28, %rsp
               	retq
