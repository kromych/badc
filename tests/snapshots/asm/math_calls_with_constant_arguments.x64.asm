
math_calls_with_constant_arguments.x64:	file format elf64-x86-64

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
               	subq	$0x258, %rsp            # imm = 0x258
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x8(%rsp)
               	movl	$0x3e99999a, 0x10(%rsp) # imm = 0x3E99999A
               	movsd	0x8(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x10(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x18(%rsp)
               	movl	$0x40200000, 0x20(%rsp) # imm = 0x40200000
               	movsd	0x18(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x20(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x28(%rsp)
               	movl	$0xbf333333, 0x30(%rsp) # imm = 0xBF333333
               	movsd	0x28(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x30(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x38(%rsp)
               	movl	$0x3fa00000, 0x40(%rsp) # imm = 0x3FA00000
               	movsd	0x38(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x40(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x48(%rsp)
               	movl	$0x40400000, 0x50(%rsp) # imm = 0x40400000
               	movsd	0x48(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x50(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x58(%rsp)
               	movl	$0x3f000000, 0x60(%rsp) # imm = 0x3F000000
               	movsd	0x58(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x60(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x68(%rsp)
               	movl	$0x41200000, 0x70(%rsp) # imm = 0x41200000
               	movsd	0x68(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x70(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x78(%rsp)
               	movl	$0x40000000, 0x80(%rsp) # imm = 0x40000000
               	movsd	0x78(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x80(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x88(%rsp)
               	movl	$0xbfc00000, 0x90(%rsp) # imm = 0xBFC00000
               	movsd	0x88(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x90(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x98(%rsp)
               	movl	$0x3ecccccd, 0xa0(%rsp) # imm = 0x3ECCCCCD
               	movsd	0x98(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0xa0(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0xa8(%rsp)
               	movl	$0x3f8ccccd, 0xb0(%rsp) # imm = 0x3F8CCCCD
               	movsd	0xa8(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0xb0(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0xb8(%rsp)
               	movl	$0x40600000, 0xc0(%rsp) # imm = 0x40600000
               	movsd	0xb8(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0xc0(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0xc8(%rsp)
               	movl	$0x3e99999a, 0xd0(%rsp) # imm = 0x3E99999A
               	movsd	0xc8(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0xd0(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0xd8(%rsp)
               	movl	$0x3c23d70a, 0xe0(%rsp) # imm = 0x3C23D70A
               	movsd	0xd8(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0xe0(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0xe8(%rsp)
               	movl	$0x40e00000, 0xf0(%rsp) # imm = 0x40E00000
               	movsd	0xe8(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0xf0(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0xf8(%rsp)
               	movl	$0x40400000, 0x100(%rsp) # imm = 0x40400000
               	movsd	0xf8(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x100(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x108(%rsp)
               	movl	$0x3ca3d70a, 0x110(%rsp) # imm = 0x3CA3D70A
               	movsd	0x108(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x110(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x118(%rsp)
               	movl	$0x40a00000, 0x120(%rsp) # imm = 0x40A00000
               	movsd	0x118(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x120(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x128(%rsp)
               	movl	$0x3f800000, 0x130(%rsp) # imm = 0x3F800000
               	movsd	0x128(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x130(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x138(%rsp)
               	movl	$0x3f000000, 0x140(%rsp) # imm = 0x3F000000
               	movsd	0x138(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x140(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x148(%rsp)
               	movl	$0x40000000, 0x150(%rsp) # imm = 0x40000000
               	movsd	<rip>, %xmm0
               	movsd	0x148(%rsp), %xmm1
               	sqrtsd	%xmm1, %xmm1
               	vsubsd	%xmm1, %xmm0, %xmm2
               	vandpd	<rip>, %xmm2, %xmm2
               	vandpd	<rip>, %xmm1, %xmm3
               	vmulsd	<rip>, %xmm3, %xmm3
               	comisd	%xmm2, %xmm3
               	jae	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movss	0x150(%rsp), %xmm1
               	sqrtss	%xmm1, %xmm1
               	cvtss2sd	%xmm1, %xmm1
               	vsubsd	%xmm1, %xmm0, %xmm2
               	vandpd	<rip>, %xmm2, %xmm2
               	vandpd	<rip>, %xmm1, %xmm3
               	vmulsd	<rip>, %xmm3, %xmm3
               	comisd	%xmm2, %xmm3
               	jae	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x158(%rsp)
               	movl	$0x3f666666, 0x160(%rsp) # imm = 0x3F666666
               	movsd	0x158(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x160(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x168(%rsp)
               	movl	$0x3f19999a, 0x170(%rsp) # imm = 0x3F19999A
               	movsd	0x168(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x170(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x178(%rsp)
               	movl	$0x40900000, 0x180(%rsp) # imm = 0x40900000
               	movsd	0x178(%rsp), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x180(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x188(%rsp)
               	movl	$0xc0200000, 0x190(%rsp) # imm = 0xC0200000
               	movsd	<rip>, %xmm0
               	movsd	0x188(%rsp), %xmm1
               	roundsd	$0x9, %xmm1, %xmm1
               	vsubsd	%xmm1, %xmm0, %xmm2
               	vandpd	<rip>, %xmm2, %xmm2
               	vandpd	<rip>, %xmm1, %xmm3
               	vmulsd	<rip>, %xmm3, %xmm3
               	comisd	%xmm2, %xmm3
               	jae	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movss	0x190(%rsp), %xmm1
               	roundss	$0x9, %xmm1, %xmm1
               	cvtss2sd	%xmm1, %xmm1
               	vsubsd	%xmm1, %xmm0, %xmm2
               	vandpd	<rip>, %xmm2, %xmm2
               	vandpd	<rip>, %xmm1, %xmm3
               	vmulsd	<rip>, %xmm3, %xmm3
               	comisd	%xmm2, %xmm3
               	jae	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x198(%rsp)
               	movl	$0xc0200000, 0x1a0(%rsp) # imm = 0xC0200000
               	movsd	<rip>, %xmm0
               	movsd	0x198(%rsp), %xmm1
               	roundsd	$0xa, %xmm1, %xmm1
               	vsubsd	%xmm1, %xmm0, %xmm2
               	vandpd	<rip>, %xmm2, %xmm2
               	vandpd	<rip>, %xmm1, %xmm3
               	vmulsd	<rip>, %xmm3, %xmm3
               	comisd	%xmm2, %xmm3
               	jae	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movss	0x1a0(%rsp), %xmm1
               	roundss	$0xa, %xmm1, %xmm1
               	cvtss2sd	%xmm1, %xmm1
               	vsubsd	%xmm1, %xmm0, %xmm2
               	vandpd	<rip>, %xmm2, %xmm2
               	vandpd	<rip>, %xmm1, %xmm3
               	vmulsd	<rip>, %xmm3, %xmm3
               	comisd	%xmm2, %xmm3
               	jae	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x1a8(%rsp)
               	movl	$0xc0200000, 0x1b0(%rsp) # imm = 0xC0200000
               	movsd	<rip>, %xmm0
               	movsd	0x1a8(%rsp), %xmm1
               	roundsd	$0xb, %xmm1, %xmm1
               	vsubsd	%xmm1, %xmm0, %xmm2
               	vandpd	<rip>, %xmm2, %xmm2
               	vandpd	<rip>, %xmm1, %xmm3
               	vmulsd	<rip>, %xmm3, %xmm3
               	comisd	%xmm2, %xmm3
               	jae	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movss	0x1b0(%rsp), %xmm1
               	roundss	$0xb, %xmm1, %xmm1
               	cvtss2sd	%xmm1, %xmm1
               	vsubsd	%xmm1, %xmm0, %xmm2
               	vandpd	<rip>, %xmm2, %xmm2
               	vandpd	<rip>, %xmm1, %xmm3
               	vmulsd	<rip>, %xmm3, %xmm3
               	comisd	%xmm2, %xmm3
               	jae	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x1b8(%rsp)
               	movl	$0xc0200000, 0x1c0(%rsp) # imm = 0xC0200000
               	movsd	<rip>, %xmm0
               	movsd	0x1b8(%rsp), %xmm1
               	vandpd	<rip>, %xmm1, %xmm1
               	vsubsd	%xmm1, %xmm0, %xmm2
               	vandpd	<rip>, %xmm2, %xmm2
               	vandpd	<rip>, %xmm1, %xmm3
               	vmulsd	<rip>, %xmm3, %xmm3
               	comisd	%xmm2, %xmm3
               	jae	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movss	0x1c0(%rsp), %xmm1
               	vandpd	<rip>, %xmm1, %xmm1
               	cvtss2sd	%xmm1, %xmm1
               	vsubsd	%xmm1, %xmm0, %xmm2
               	vandpd	<rip>, %xmm2, %xmm2
               	vandpd	<rip>, %xmm1, %xmm3
               	vmulsd	<rip>, %xmm3, %xmm3
               	comisd	%xmm2, %xmm3
               	jae	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x1c8(%rsp)
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x1d0(%rsp)
               	movl	$0x40500000, 0x1d8(%rsp) # imm = 0x40500000
               	movl	$0x40200000, 0x1e0(%rsp) # imm = 0x40200000
               	movsd	0x1c8(%rsp), %xmm0
               	movsd	0x1d0(%rsp), %xmm1
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x1d8(%rsp), %xmm0
               	movss	0x1e0(%rsp), %xmm1
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x1e8(%rsp)
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x1f0(%rsp)
               	movl	$0xbf800000, 0x1f8(%rsp) # imm = 0xBF800000
               	movl	$0xc0000000, 0x200(%rsp) # imm = 0xC0000000
               	movsd	0x1e8(%rsp), %xmm0
               	movsd	0x1f0(%rsp), %xmm1
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movss	0x1f8(%rsp), %xmm0
               	movss	0x200(%rsp), %xmm1
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	subsd	%xmm1, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm1, %xmm2
               	vmulsd	<rip>, %xmm2, %xmm2
               	comisd	%xmm0, %xmm2
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	callq	<addr>
               	movq	%xmm0, %rax
               	shrq	$0x3f, %rax
               	testl	%eax, %eax
               	je	<addr>
               	xorps	%xmm0, %xmm0
               	callq	<addr>
               	movq	%xmm0, %rax
               	shrq	$0x3f, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	movsd	<rip>, %xmm0
               	callq	<addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rax
               	jbe	<addr>
               	movsd	<rip>, %xmm0
               	callq	<addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rax
               	jbe	<addr>
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	callq	<addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rax
               	ja	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorps	%xmm0, %xmm0
               	callq	<addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	xorps	%xmm0, %xmm0
               	movsd	<rip>, %xmm1
               	callq	<addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movsd	<rip>, %xmm0
               	callq	<addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movss	<rip>, %xmm0
               	callq	<addr>
               	movss	%xmm0, (%rsp)
               	movl	(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	je	<addr>
               	addl	$0x1, <rip> # <addr>
               	movsd	<rip>, %xmm0
               	callq	<addr>
               	xorps	%xmm1, %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	callq	<addr>
               	xorps	%xmm1, %xmm1
               	comisd	%xmm0, %xmm1
               	jae	<addr>
               	movsd	<rip>, %xmm0
               	callq	<addr>
               	movsd	<rip>, %xmm1
               	comisd	%xmm0, %xmm1
               	jbe	<addr>
               	addl	$0x1, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	addq	$0x258, %rsp            # imm = 0x258
               	retq
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
