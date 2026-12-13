
scanf_reads_what_printf_wrote.x64:	file format elf64-x86-64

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
               	subq	$0x2c8, %rsp            # imm = 0x2C8
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x80, %rsp
               	movl	$0x0, 0xc8(%rsp)
               	movl	$0x0, 0xd0(%rsp)
               	movsd	<rip>, %xmm1
               	movabsq	$-0x3000000000000000, %rax # imm = 0xD000000000000000
               	movq	%rax, 0x90(%rsp)
               	movq	$0x4000, 0x98(%rsp)     # imm = 0x4000
               	movabsq	$-0x548f01e838653936, %rax # imm = 0xAB70FE17C79AC6CA
               	movq	%rax, 0xa0(%rsp)
               	movq	$0xbc1a, 0xa8(%rsp)     # imm = 0xBC1A
               	movabsq	$-0x4000000000000000, %rax # imm = 0xC000000000000000
               	movq	%rax, 0xb0(%rsp)
               	movq	$0x3fff, 0xb8(%rsp)     # imm = 0x3FFF
               	movsd	<rip>, %xmm0
               	leaq	0x90(%rsp), %rax
               	leaq	0xa0(%rsp), %rcx
               	leaq	0xb0(%rsp), %rdx
               	movq	$-0x499602d2, (%rsp)    # imm = 0xB669FD2E
               	movabsq	$0x20000000000001, %r10 # imm = 0x20000000000001
               	movq	%r10, 0x8(%rsp)
               	movl	$0xee6b2800, %r10d      # imm = 0xEE6B2800
               	movq	%r10, 0x10(%rsp)
               	movl	$0xdeadbeef, %r10d      # imm = 0xDEADBEEF
               	movq	%r10, 0x18(%rsp)
               	movq	$0x1ed, 0x20(%rsp)      # imm = 0x1ED
               	leaq	<rip>, %r10
               	movq	%r10, 0x60(%rsp)
               	movq	$0x71, 0x68(%rsp)
               	movq	$0x1234, 0x70(%rsp)     # imm = 0x1234
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	movq	%rcx, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x40(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x48(%rsp)
               	movq	%rdx, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x50(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x58(%rsp)
               	leaq	0x150(%rsp), %rdi
               	movl	$0x100, %esi            # imm = 0x100
               	leaq	<rip>, %rdx
               	movq	$-0x64, %rcx
               	movq	$-0x3039, %r8           # imm = 0xCFC7
               	movq	$-0x7fffffff, %r9       # imm = 0x80000001
               	movb	$0x2, %al
               	callq	<addr>
               	leaq	<rip>, %rdi
               	leaq	0x150(%rsp), %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	0x100(%rsp), %r10
               	movq	%r10, (%rsp)
               	leaq	0x108(%rsp), %r10
               	movq	%r10, 0x8(%rsp)
               	leaq	0x110(%rsp), %r10
               	movq	%r10, 0x10(%rsp)
               	leaq	0xf0(%rsp), %r10
               	movq	%r10, 0x18(%rsp)
               	leaq	0x118(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	leaq	0x120(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	leaq	0x90(%rsp), %r10
               	movq	%r10, 0x30(%rsp)
               	leaq	0xa0(%rsp), %r10
               	movq	%r10, 0x38(%rsp)
               	leaq	0xb0(%rsp), %r10
               	movq	%r10, 0x40(%rsp)
               	leaq	0x130(%rsp), %r10
               	movq	%r10, 0x48(%rsp)
               	leaq	0xc0(%rsp), %r10
               	movq	%r10, 0x50(%rsp)
               	leaq	0x128(%rsp), %r10
               	movq	%r10, 0x58(%rsp)
               	leaq	0xc8(%rsp), %r10
               	movq	%r10, 0x60(%rsp)
               	leaq	0x150(%rsp), %rdi
               	leaq	<rip>, %rsi
               	leaq	0xd8(%rsp), %rdx
               	leaq	0xe0(%rsp), %rcx
               	leaq	0xe8(%rsp), %r8
               	leaq	0xf8(%rsp), %r9
               	movb	$0x0, %al
               	callq	<addr>
               	movq	%rax, %rbx
               	movsbq	0xd8(%rsp), %rcx
               	movswq	0xe0(%rsp), %r8
               	movl	0xe8(%rsp), %r9d
               	movss	0x118(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movsd	0x120(%rsp), %xmm1
               	leaq	0x90(%rsp), %rax
               	leaq	0xa0(%rsp), %rdx
               	leaq	0xb0(%rsp), %rsi
               	movq	0xf8(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	0x100(%rsp), %r10
               	movq	%r10, 0x8(%rsp)
               	movl	0x108(%rsp), %r10d
               	movq	%r10, 0x10(%rsp)
               	movq	0x110(%rsp), %r10
               	movq	%r10, 0x18(%rsp)
               	movslq	0xf0(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	leaq	0x130(%rsp), %r10
               	movq	%r10, 0x60(%rsp)
               	movsbq	0xc0(%rsp), %r10
               	movq	%r10, 0x68(%rsp)
               	movq	0x128(%rsp), %r10
               	movq	%r10, 0x70(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	movq	%rdx, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x40(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x48(%rsp)
               	movq	%rsi, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x50(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x58(%rsp)
               	leaq	0x250(%rsp), %rdi
               	movl	$0x100, %esi            # imm = 0x100
               	leaq	<rip>, %rdx
               	movb	$0x2, %al
               	callq	<addr>
               	movl	0xc8(%rsp), %ebp
               	leaq	0x150(%rsp), %rdi
               	callq	<addr>
               	cmpl	%eax, %ebp
               	sete	%bpl
               	movzbq	%bpl, %rbp
               	leaq	0x150(%rsp), %rdi
               	leaq	0x250(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	0x250(%rsp), %rcx
               	movq	%rbx, %rsi
               	movq	%rbp, %rdx
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	leaq	0x140(%rsp), %rdx
               	leaq	0xc0(%rsp), %rcx
               	movb	$0x0, %al
               	callq	<addr>
               	movq	%rax, %rsi
               	movsbq	0xc0(%rsp), %rcx
               	leaq	<rip>, %rdi
               	leaq	0x140(%rsp), %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	leaq	0xd0(%rsp), %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	movq	%rax, %rbx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	leaq	0xd0(%rsp), %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	movq	%rax, %rbp
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	leaq	0xd0(%rsp), %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%rbx, %rsi
               	movq	%rbp, %rdx
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	leaq	0xe8(%rsp), %rdx
               	leaq	0xf0(%rsp), %rcx
               	leaq	0xd0(%rsp), %r8
               	movb	$0x0, %al
               	callq	<addr>
               	movq	%rax, %rbx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	leaq	0xd0(%rsp), %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	movq	%rax, %rdx
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	xorl	%eax, %eax
               	addq	$0x80, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0x2c8, %rsp            # imm = 0x2C8
               	retq
               	leaq	<rip>, %rcx
               	jmp	<addr>
